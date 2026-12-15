/*
 * displaywatch: print the preferred mode of each connected connector of a
 * DRM device, once at the start and again whenever the kernel reports a
 * change (a kevent EVFILT_DEVICE, NOTE_CHANGE, on the device), as lines
 * of the form
 *
 *	Virtual-1 1720x720@75
 *
 * The connector names are those Hyprland gives its monitors. A line is
 * printed only when it differs from the last one for that connector.
 *
 * usage: displaywatch
 *
 * In the Try OmakaseBSD VM, bochsdrm(4) probes the display's modes again
 * and reports a change when the app gives the display another size; see
 * follow-display.
 *
 * The change is awaited on the render node. The primary node, which the
 * modes are read from, is open only for that moment: on OpenBSD the first
 * to open it becomes the DRM master, for as long as it keeps it open, and
 * the compositor could then not set modes. The modes are those the kernel
 * probed; this program, not being the master, does not probe them itself.
 */

#include <sys/types.h>
#include <sys/event.h>

#include <err.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include <xf86drm.h>
#include <xf86drmMode.h>

#define MAXCONN	16

static struct {
	uint32_t	id;
	char		line[128];
} seen[MAXCONN];

#define CARD	"/dev/dri/card0"
#define RENDER	"/dev/dri/renderD128"

static void
report(void)
{
	drmModeResPtr res;
	drmModeConnectorPtr conn;
	drmModeModeInfoPtr mode;
	const char *type;
	char line[128];
	int fd, i, j, k;

	if ((fd = open(CARD, O_RDWR | O_CLOEXEC)) == -1) {
		warn("%s", CARD);
		return;
	}
	if ((res = drmModeGetResources(fd)) == NULL) {
		warn("drmModeGetResources");
		close(fd);
		return;
	}
	for (i = 0; i < res->count_connectors && i < MAXCONN; i++) {
		conn = drmModeGetConnectorCurrent(fd, res->connectors[i]);
		if (conn == NULL)
			continue;
		mode = NULL;
		if (conn->connection == DRM_MODE_CONNECTED) {
			for (j = 0; j < conn->count_modes; j++)
				if (conn->modes[j].type & DRM_MODE_TYPE_PREFERRED) {
					mode = &conn->modes[j];
					break;
				}
		}
		if (mode != NULL) {
			type = drmModeGetConnectorTypeName(
			    conn->connector_type);
			snprintf(line, sizeof(line), "%s-%u %ux%u@%u",
			    type ? type : "Unknown", conn->connector_type_id,
			    mode->hdisplay, mode->vdisplay, mode->vrefresh);
			for (k = 0; k < MAXCONN; k++)
				if (seen[k].id == conn->connector_id ||
				    seen[k].id == 0)
					break;
			if (k < MAXCONN && strcmp(seen[k].line, line) != 0) {
				seen[k].id = conn->connector_id;
				strlcpy(seen[k].line, line,
				    sizeof(seen[k].line));
				printf("%s\n", line);
				fflush(stdout);
			}
		}
		drmModeFreeConnector(conn);
	}
	drmModeFreeResources(res);
	close(fd);
}

int
main(int argc, char *argv[])
{
	struct kevent kev;
	int fd, kq;

	if (argc > 1) {
		fprintf(stderr, "usage: displaywatch\n");
		return 1;
	}
	if ((fd = open(RENDER, O_RDWR | O_CLOEXEC)) == -1)
		err(1, "%s", RENDER);
	if ((kq = kqueue()) == -1)
		err(1, "kqueue");
	EV_SET(&kev, fd, EVFILT_DEVICE, EV_ADD | EV_CLEAR, NOTE_CHANGE, 0,
	    NULL);
	if (kevent(kq, &kev, 1, NULL, 0, NULL) == -1)
		err(1, "kevent");

	/*
	 * No pledge(2): its "drm" promise does not cover the mode setting
	 * ioctls used here.
	 */
	if (unveil(CARD, "rw") == -1 || unveil(NULL, NULL) == -1)
		err(1, "unveil");

	report();
	for (;;) {
		if (kevent(kq, NULL, 0, &kev, 1, NULL) == -1)
			err(1, "kevent");
		if (kev.filter == EVFILT_DEVICE && (kev.fflags & NOTE_CHANGE))
			report();
	}
}
