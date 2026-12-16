/*
 * try-clipboard: the Try OmakaseBSD VM's half of the shared clipboard.
 *
 * The app gives the VM a second network interface of its own, which
 * reaches nothing but the app: QEMU passes a connection to LINKADDR port
 * LINKPORT on it to a socket of the app (a "guestfwd" of a "restrict"ed
 * user network; try/setup.sh sets the interface up and lets only the
 * desktop's user connect). Text copied in the desktop goes to the app,
 * which puts it on the Mac's pasteboard, and text copied on the Mac comes
 * back the same way and is put on the desktop's clipboard with wl-copy.
 *
 *   try-clipboard                the daemon, in the desktop session; it
 *                                exits when the connection ends, and
 *                                with 75 when another one runs
 *   try-clipboard -e FD          run by "wl-paste --watch": copies the
 *                                clipboard's text from stdin to FD
 *
 * Messages in both directions are "OCB1", a type byte, the length as 4
 * bytes big-endian and the text, at most MAXTEXT bytes. The types: 'T',
 * UTF-8 text; 'H', no text, a hello: the daemon sends one once it is
 * is open, and answers one from the app, which sends one when it
 * connects. The app answers the daemon's with the Mac's text, so that
 * what was copied on the Mac before can be pasted here. A reader that
 * loses its place looks for the next "OCB1".
 *
 * What is on the desktop's clipboard when the daemon starts stays here:
 * the first report of wl-paste --watch, the clipboard as it is, is not
 * sent.
 *
 * Neither side sends back what it was just given: the daemon remembers
 * the last text it put on the clipboard and skips the one copy event
 * that wl-copy causes with it.
 */

#include <sys/types.h>
#include <sys/file.h>
#include <sys/socket.h>
#include <sys/wait.h>

#include <netinet/in.h>
#include <arpa/inet.h>

#include <err.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define MAXTEXT		(1024 * 1024)
#define HEADER		9
#define MAGIC		"OCB1"
#define TYPE_TEXT	'T'
#define TYPE_HELLO	'H'
#define LINKADDR	"10.254.254.100"
#define LINKPORT	7277

static pid_t	 watch = -1;	/* wl-paste --watch */
static char	*echo;		/* the last text put on the clipboard */
static size_t	 echolen;
static int	 haveecho;

/* The watcher goes with the daemon, which exits when the connection ends. */
static void
stopwatch(void)
{
	if (watch > 0)
		kill(watch, SIGTERM);
}

static void
onsignal(int sig)
{
	if (watch > 0)
		kill(watch, SIGTERM);
	_exit(128 + sig);
}

static void
put32(unsigned char *p, uint32_t v)
{
	p[0] = v >> 24; p[1] = v >> 16; p[2] = v >> 8; p[3] = v;
}

static uint32_t
get32(const unsigned char *p)
{
	return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 |
	    (uint32_t)p[2] << 8 | p[3];
}

static int
writeall(int fd, const void *buf, size_t len)
{
	const char *p = buf;
	struct pollfd pfd;
	ssize_t n;

	while (len > 0) {
		n = write(fd, p, len);
		if (n == -1) {
			if (errno == EINTR)
				continue;
			if (errno != EAGAIN)
				return -1;
			pfd.fd = fd;
			pfd.events = POLLOUT;
			/* The app is away: drop the message after a while. */
			if (poll(&pfd, 1, 5000) <= 0)
				return -1;
			continue;
		}
		p += n;
		len -= n;
	}
	return 0;
}

static int
sendmessage(int fd, int type, const char *text, size_t len)
{
	unsigned char h[HEADER];

	memcpy(h, MAGIC, 4);
	h[4] = type;
	put32(h + 5, len);
	if (writeall(fd, h, HEADER) == -1)
		return -1;
	return writeall(fd, text, len);
}

/* -e: read the clipboard's text from stdin and hand it to the daemon. */
static int
emit(int fd)
{
	char *buf;
	size_t len = 0;
	ssize_t n;

	if ((buf = malloc(MAXTEXT + 1)) == NULL)
		return 1;
	while (len <= MAXTEXT &&
	    (n = read(STDIN_FILENO, buf + len, MAXTEXT + 1 - len)) != 0) {
		if (n == -1) {
			if (errno == EINTR)
				continue;
			return 1;
		}
		len += n;
	}
	/*
	 * Too long or empty: an empty message, so that the daemon still
	 * counts the report, and the Mac keeps what it has.
	 */
	if (len > MAXTEXT)
		len = 0;
	return sendmessage(fd, TYPE_TEXT, buf, len) == -1;
}

/* Put text on the desktop's clipboard with wl-copy. */
static void
setclipboard(const char *text, size_t len)
{
	int p[2], status;
	pid_t pid;

	if (pipe(p) == -1)
		return;
	switch (pid = fork()) {
	case -1:
		close(p[0]);
		close(p[1]);
		return;
	case 0:
		dup2(p[0], STDIN_FILENO);
		close(p[0]);
		close(p[1]);
		execlp("wl-copy", "wl-copy", "--type", "text/plain;charset=utf-8",
		    (char *)NULL);
		_exit(127);
	}
	close(p[0]);
	if (writeall(p[1], text, len) == 0) {
		free(echo);
		if ((echo = malloc(len ? len : 1)) != NULL) {
			memcpy(echo, text, len);
			echolen = len;
			haveecho = 1;
		}
	}
	close(p[1]);
	while (waitpid(pid, &status, 0) == -1 && errno == EINTR)
		;
}

/*
 * A buffer of bytes from one side, from which whole messages are taken.
 * Returns the length of the text of a message at buf, -1 when more bytes
 * are needed; skips bytes that do not start a message.
 */
struct reader {
	unsigned char	*buf;
	size_t		 len;
};

static ssize_t
nextmessage(struct reader *r, unsigned char **text)
{
	uint32_t n;
	size_t skip;

	for (;;) {
		if (r->len < HEADER)
			return -1;
		if (memcmp(r->buf, MAGIC, 4) != 0 ||
		    (r->buf[4] != TYPE_TEXT && r->buf[4] != TYPE_HELLO) ||
		    (n = get32(r->buf + 5)) > MAXTEXT) {
			/* Lost: move to the next "O". */
			for (skip = 1; skip < r->len && r->buf[skip] != 'O';
			    skip++)
				;
			memmove(r->buf, r->buf + skip, r->len - skip);
			r->len -= skip;
			continue;
		}
		if (r->len < HEADER + n)
			return -1;
		*text = r->buf + HEADER;
		return n;
	}
}

static void
consume(struct reader *r, size_t n)
{
	memmove(r->buf, r->buf + HEADER + n, r->len - HEADER - n);
	r->len -= HEADER + n;
}

static int
readinto(int fd, struct reader *r)
{
	ssize_t n;

	n = read(fd, r->buf + r->len, HEADER + MAXTEXT - r->len);
	if (n > 0)
		r->len += n;
	return n;
}

static int
openlink(void)
{
	struct sockaddr_in sin;
	int fd;

	memset(&sin, 0, sizeof(sin));
	sin.sin_len = sizeof(sin);
	sin.sin_family = AF_INET;
	sin.sin_port = htons(LINKPORT);
	if (inet_pton(AF_INET, LINKADDR, &sin.sin_addr) != 1)
		errx(1, "bad address");
	if ((fd = socket(AF_INET, SOCK_STREAM, 0)) == -1)
		err(1, "socket");
	/* Not the app's VM, or its interface is not up: nothing to do. */
	if (connect(fd, (struct sockaddr *)&sin, sizeof(sin)) == -1)
		exit(1);
	if (fcntl(fd, F_SETFL, fcntl(fd, F_GETFL) | O_NONBLOCK) == -1)
		err(1, "fcntl");
	return fd;
}

int
main(int argc, char *argv[])
{
	struct reader fromhost, fromwatch;
	struct pollfd pfd[2];
	unsigned char *text;
	int first = 1;
	char lockpath[1024], fdarg[16];
	const char *rt;
	ssize_t n;
	int conn, p[2], lock;

	if (argc == 3 && strcmp(argv[1], "-e") == 0)
		return emit(atoi(argv[2]));
	if (argc != 1) {
		fprintf(stderr, "usage: try-clipboard | -e fd\n");
		return 64;
	}

	/* One daemon per session: Hyprland may run its autostart again. */
	if ((rt = getenv("XDG_RUNTIME_DIR")) == NULL)
		errx(1, "no XDG_RUNTIME_DIR");
	snprintf(lockpath, sizeof(lockpath), "%s/try-clipboard.lock", rt);
	if ((lock = open(lockpath, O_RDWR | O_CREAT | O_CLOEXEC, 0600)) == -1)
		err(1, "%s", lockpath);
	if (flock(lock, LOCK_EX | LOCK_NB) == -1)
		return 75;	/* EX_TEMPFAIL: another one runs */

	signal(SIGPIPE, SIG_IGN);
	conn = openlink();
	if (pledge("stdio proc exec flock", NULL) == -1)
		err(1, "pledge");

	/*
	 * wl-paste runs "try-clipboard -e FD" with the clipboard's text on
	 * stdin at every change; FD is the write end of this pipe.
	 */
	if (pipe(p) == -1)
		err(1, "pipe");
	fcntl(p[0], F_SETFD, FD_CLOEXEC);
	fcntl(conn, F_SETFD, FD_CLOEXEC);
	snprintf(fdarg, sizeof(fdarg), "%d", p[1]);
	switch (watch = fork()) {
	case -1:
		err(1, "fork");
	case 0:
		execlp("wl-paste", "wl-paste", "--type", "text", "--watch",
		    "/usr/local/libexec/try-clipboard", "-e", fdarg, (char *)NULL);
		err(127, "wl-paste");
	}
	close(p[1]);
	atexit(stopwatch);
	signal(SIGTERM, onsignal);
	signal(SIGHUP, onsignal);
	signal(SIGINT, onsignal);

	if ((fromhost.buf = malloc(HEADER + MAXTEXT)) == NULL ||
	    (fromwatch.buf = malloc(HEADER + MAXTEXT)) == NULL)
		err(1, NULL);
	fromhost.len = fromwatch.len = 0;

	sendmessage(conn, TYPE_HELLO, NULL, 0);

	pfd[0].fd = conn;
	pfd[0].events = POLLIN;
	pfd[1].fd = p[0];
	pfd[1].events = POLLIN;
	for (;;) {
		if (poll(pfd, 2, -1) == -1) {
			if (errno == EINTR)
				continue;
			err(1, "poll");
		}
		if (pfd[0].revents & (POLLIN | POLLHUP)) {
			n = readinto(conn, &fromhost);
			if (n == -1 && errno != EAGAIN && errno != EINTR)
				err(1, "read");
			if (n == 0)
				exit(0);	/* the app's side closed */
			while ((n = nextmessage(&fromhost, &text)) >= 0) {
				if (fromhost.buf[4] == TYPE_HELLO)
					sendmessage(conn, TYPE_HELLO, NULL, 0);
				else if (n > 0)
					setclipboard((char *)text, n);
				consume(&fromhost, n);
			}
		}
		if (pfd[1].revents & (POLLIN | POLLHUP)) {
			n = readinto(p[0], &fromwatch);
			if (n == 0)
				errx(1, "wl-paste exited");
			while ((n = nextmessage(&fromwatch, &text)) >= 0) {
				if (first) {
					/*
					 * The clipboard as it was. If it is the
					 * app's text, wl-copy was quicker than
					 * wl-paste and its change will not come.
					 */
					first = 0;
					if (haveecho && (size_t)n == echolen &&
					    memcmp(text, echo, n) == 0)
						haveecho = 0;
				} else if (n == 0)
					;
				else if (haveecho && (size_t)n == echolen &&
				    memcmp(text, echo, n) == 0)
					haveecho = 0;	/* our own copy */
				else {
					haveecho = 0;
					sendmessage(conn, TYPE_TEXT, (char *)text, n);
				}
				consume(&fromwatch, n);
			}
		}
	}
}
