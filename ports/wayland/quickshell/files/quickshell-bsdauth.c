/*
 * Checks the password of the user who runs it, read from standard input,
 * with BSD Authentication. Exit status 0 if it is right, 1 if not.
 *
 * Quickshell's Pam module calls this on OpenBSD, where there is no PAM.
 * It is a program of its own because auth_userokay(3) needs group auth,
 * which a helper this small can be given and Quickshell can not.
 *
 * A right password also goes to gnome-keyring, as pam_gnome_keyring does
 * on systems with PAM: it unlocks the user's login keyring, and creates
 * it with that password if there is none. A running daemon gets it over
 * its control socket; with none running, one is started with it. That
 * happens in the background, without group auth, and when gnome-keyring
 * is not installed, nothing happens.
 */

#include <sys/types.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <sys/wait.h>

#include <login_cap.h>
#include <bsd_auth.h>
#include <err.h>
#include <errno.h>
#include <fcntl.h>
#include <pwd.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#ifndef GNOME_KEYRING_DAEMON
#define GNOME_KEYRING_DAEMON	"/usr/local/bin/gnome-keyring-daemon"
#endif

/* GKD_CONTROL_OP_UNLOCK and GKD_CONTROL_RESULT_OK in gnome-keyring */
#define KEYRING_OP_UNLOCK	1
#define KEYRING_RESULT_OK	0

static int
writeall(int fd, const void *buf, size_t len)
{
	const char *p = buf;
	ssize_t n;

	while (len > 0) {
		if ((n = write(fd, p, len)) == -1) {
			if (errno == EINTR)
				continue;
			return -1;
		}
		p += n;
		len -= n;
	}
	return 0;
}

static int
readall(int fd, void *buf, size_t len)
{
	char *p = buf;
	ssize_t n;

	while (len > 0) {
		if ((n = read(fd, p, len)) == -1) {
			if (errno == EINTR)
				continue;
			return -1;
		}
		if (n == 0)
			return -1;
		p += n;
		len -= n;
	}
	return 0;
}

static void
put32(unsigned char *p, uint32_t v)
{
	p[0] = v >> 24;
	p[1] = v >> 16;
	p[2] = v >> 8;
	p[3] = v;
}

/*
 * Hands the password to the daemon listening on the control socket, the
 * way gkr-pam-client.c does. Returns 0 if it took it, -1 if no daemon
 * listens there, 1 if it failed otherwise.
 */
static int
unlock_running(const char *path, const char *pw)
{
	struct sockaddr_un sun;
	unsigned char msg[12], res[8];
	size_t len = strlen(pw);
	uid_t uid;
	gid_t gid;
	int s, r = 1;

	memset(&sun, 0, sizeof(sun));
	sun.sun_family = AF_UNIX;
	if (strlcpy(sun.sun_path, path, sizeof(sun.sun_path)) >=
	    sizeof(sun.sun_path))
		return 1;

	if ((s = socket(AF_UNIX, SOCK_STREAM, 0)) == -1)
		return 1;
	if (connect(s, (struct sockaddr *)&sun, sizeof(sun)) == -1) {
		r = (errno == ENOENT || errno == ECONNREFUSED) ? -1 : 1;
		close(s);
		return r;
	}

	/* Tell the password only to a daemon of the same user. */
	if (getpeereid(s, &uid, &gid) == -1 || uid != getuid()) {
		warnx("%s: not the user's own daemon", path);
		goto done;
	}

	/* The credentials byte, then: length, operation, the password. */
	put32(msg, 12 + len);
	put32(msg + 4, KEYRING_OP_UNLOCK);
	put32(msg + 8, len);
	if (writeall(s, "", 1) == -1 || writeall(s, msg, sizeof(msg)) == -1 ||
	    writeall(s, pw, len) == -1 || readall(s, res, sizeof(res)) == -1)
		goto done;

	if (res[4] || res[5] || res[6] || res[7] != KEYRING_RESULT_OK)
		warnx("gnome-keyring did not unlock the login keyring (%u)",
		    res[7]);
	else
		r = 0;
done:
	close(s);
	return r;
}

/*
 * Starts a daemon that unlocks, or creates, the login keyring with the
 * password it reads on standard input. It goes to the background once
 * it is ready, so waiting for it does not take long.
 */
static void
start_daemon(const char *pw)
{
	int p[2], fd, status;
	pid_t pid;

	if (pipe(p) == -1)
		return;
	switch (pid = fork()) {
	case -1:
		close(p[0]);
		close(p[1]);
		return;
	case 0:
		close(p[1]);
		dup2(p[0], STDIN_FILENO);
		close(p[0]);
		/* It prints the environment variables it sets there. */
		if ((fd = open("/dev/null", O_WRONLY)) != -1)
			dup2(fd, STDOUT_FILENO);
		execl(GNOME_KEYRING_DAEMON, "gnome-keyring-daemon",
		    "--daemonize", "--unlock", "--components=pkcs11,secrets",
		    (char *)NULL);
		_exit(127);
	}
	close(p[0]);
	writeall(p[1], pw, strlen(pw));
	close(p[1]);
	while (waitpid(pid, &status, 0) == -1 && errno == EINTR)
		;
}

static void
unlock_keyring(const char *pw)
{
	char path[sizeof(((struct sockaddr_un *)0)->sun_path)];
	const char *dir;
	int n;

	if (access(GNOME_KEYRING_DAEMON, X_OK) == -1)
		return;

	/* Where gnome-keyring-daemon puts its control socket. */
	if ((dir = getenv("GNOME_KEYRING_CONTROL")) != NULL && *dir)
		n = snprintf(path, sizeof(path), "%s/control", dir);
	else if ((dir = getenv("XDG_RUNTIME_DIR")) != NULL && *dir)
		n = snprintf(path, sizeof(path), "%s/keyring/control", dir);
	else
		return;
	if (n < 0 || (size_t)n >= sizeof(path))
		return;

	if (unlock_running(path, pw) == -1)
		start_daemon(pw);
}

int
main(void)
{
	char pw[1024], keep[1024];
	size_t len = 0;
	ssize_t n;
	struct passwd *p;
	gid_t gid;
	int ok;

	while (len < sizeof(pw) - 1 &&
	    (n = read(STDIN_FILENO, pw + len, sizeof(pw) - 1 - len)) > 0)
		len += n;
	pw[len] = '\0';

	if ((p = getpwuid(getuid())) == NULL) {
		explicit_bzero(pw, sizeof(pw));
		errx(2, "no passwd entry");
	}

	/* auth_userokay clears the password. */
	memcpy(keep, pw, len + 1);
	ok = auth_userokay(p->pw_name, NULL, NULL, pw);
	explicit_bzero(pw, sizeof(pw));

	/*
	 * The keyring, without group auth, and in the background: it must
	 * not hold up the answer.
	 */
	gid = getgid();
	if (ok && setresgid(gid, gid, gid) == 0 && fork() == 0) {
		signal(SIGPIPE, SIG_IGN);
		unlock_keyring(keep);
		explicit_bzero(keep, sizeof(keep));
		_exit(0);
	}

	explicit_bzero(keep, sizeof(keep));
	return ok ? 0 : 1;
}
