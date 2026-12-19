# Bugs in OpenBSD found by the Try image

Reports for OpenBSD, sent to bugs@openbsd.org by e-mail; no fix upstream
yet, so the workarounds in `try/` stay. Both bugs show up
when the Try OmakaseBSD VM grows its root filesystem at the first boot
(`try/mount_growfs`), on OpenBSD 8.0/arm64; they are not specific to
arm64.

## growfs(8) damages files when the cylinder group summary grows

growfs.c 1.57 (OpenBSD 8.0, unchanged in -current at the time of
writing).

When a filesystem grows past a multiple of what one fragment of the
cylinder group summary holds (128 groups with 2K fragments), the summary
needs more fragments. If cylinder group 0 has room, `updcsloc()` grows it
in place: it moves every used block in the way to a free block of the
group, copies its contents, and then updates all pointers to it with
`updrefs()`, `indirchk()` and `cond_bl_upd()`. Four mistakes on that path
damage files:

1. `cond_bl_upd()` copies the moved block once more for every reference
   it updates, but passes the new place to `wtfs()` as a fragment number
   (`dst`), where `wtfs()` takes a sector number. 16K are written at a
   quarter of the intended offset, over whatever is there. Growing a 16G
   filesystem with a 21M `/bsd` to 64G overwrote 16K of `/bsd`; the
   kernel then stopped at boot with an undefined instruction.
2. `indirchk()` updates the pointers of an indirect block in its copy in
   memory and never writes the block back. A file that reaches a moved
   block through an indirect block keeps pointing at the old place,
   which the grown summary then overwrites.
3. The loop in `updcsloc()` that calls `updrefs()` for every inode runs
   `for (inc = fs_ipg - 1; inc > 0; inc--)` and never visits inode 0 of
   a group. In group 0 that inode is unused, in every other group it is
   a real inode (`fs_ipg * cg`), and its pointers to a moved block are
   not updated.
4. `ginode()` takes whether an inode is in use from
   `cg_inosused(&aocg)`, but during that loop `aocg` always holds the
   group of the summary, group 0; the loop never reads the group it is
   in. In every other group only the inodes whose number within the group
   is in use in group 0 are looked at, so the pointers of nearly all of
   them to a moved block are not updated.

How to repeat: on a filesystem of 2G (11 groups), write files in `/` right
after newfs so that they are in group 0 directly after the summary, one
of them reached through an indirect block (a file with a hole where its
direct blocks would be: `dd bs=16k seek=12 count=2`), give a file or
directory whose inode is the first of another group, and one whose index
is above the inodes used in group 0, a fragment there, then grow to 1T
(5178 groups, a summary of 41 fragments). With each fix left out in
turn, that case fails and no other: without 1, fsck is clean but the
16K behind the moved blocks (a file written after them) differ; without
2, the file with the hole has duplicate blocks; without 3, the directory
at inode 0 of its group has a duplicate fragment and is empty; without
4, the file in that directory has a duplicate fragment. growfs as
released fails all four; with all four fixes fsck is clean and every
file is identical.

Fix (all four):

```diff
--- sbin/growfs/growfs.c
+++ sbin/growfs/growfs.c
@@ -598,7 +598,8 @@ cond_bl_upd(daddr_t *block, struct gfs_bpp *field, int fsi, int fso,
 			errx(1, "malloc failed");
 		src -= fragnum;
 		rdfs(fsbtodb(&sblock, src), (size_t)sblock.fs_bsize, ibuf, fsi);
-		wtfs(dst, (size_t)sblock.fs_bsize, ibuf, fso, Nflag);
+		wtfs(fsbtodb(&sblock, dst), (size_t)sblock.fs_bsize, ibuf, fso,
+		    Nflag);
 		free(ibuf);
 		/*
 		 * The same block can't be found again in this loop.
@@ -1333,7 +1334,10 @@ updcsloc(time_t utime, int fsi, int fso, unsigned int Nflag)
 		 * inodes.
 		 */
 		for (cg = 0; cg < osblock.fs_ncg; cg++) {
-			for (inc = osblock.fs_ipg - 1; inc > 0; inc--) {
+			/* ginode() checks cg_inosused() of aocg. */
+			rdfs(fsbtodb(&osblock, cgtod(&osblock, cg)),
+			    (size_t)osblock.fs_cgsize, (void *)&aocg, fsi);
+			for (inc = 0; inc < osblock.fs_ipg; inc++) {
 				updrefs(cg, (ino_t)inc, bp, fsi, fso, Nflag);
 			}
 		}
@@ -2120,7 +2124,7 @@ indirchk(daddr_t blksperindir, daddr_t lbn, daddr_t blkno,
     daddr_t lastlbn, struct gfs_bpp *bp, int fsi, int fso, unsigned int Nflag)
 {
 	void *ibuf;
-	int i, last;
+	int i, last, updated;
 	daddr_t iptr;
 
 	/* read in the indirect block. */
@@ -2130,6 +2134,7 @@ indirchk(daddr_t blksperindir, daddr_t lbn, daddr_t blkno,
 	rdfs(fsbtodb(&sblock, blkno), (size_t)sblock.fs_bsize, ibuf, fsi);
 	last = howmany(lastlbn - lbn, blksperindir) < NINDIR(&sblock) ?
 	    howmany(lastlbn - lbn, blksperindir) : NINDIR(&sblock);
+	updated = 0;
 	for (i = 0; i < last; i++) {
 		if (sblock.fs_magic == FS_UFS1_MAGIC)
 			iptr = ((int32_t *)ibuf)[i];
@@ -2142,12 +2147,17 @@ indirchk(daddr_t blksperindir, daddr_t lbn, daddr_t blkno,
 				((int32_t *)ibuf)[i] = iptr;
 			else
 				((daddr_t *)ibuf)[i] = iptr;
+			updated++;
 		}
 		if (blksperindir == 1)
 			continue;
 		indirchk(blksperindir / NINDIR(&sblock), lbn + blksperindir * i,
 		    iptr, lastlbn, bp, fsi, fso, Nflag);
 	}
+	/* Write back the pointers that now point to a moved block. */
+	if (updated)
+		wtfs(fsbtodb(&sblock, blkno), (size_t)sblock.fs_bsize, ibuf,
+		    fso, Nflag);
 	free(ibuf);
 }
```

The same four commits are in `try/growfs-patches/`, one per mistake.

## fsck_ffs(8) of a grown, mounted root overwrites kernel memory

ffs_vfsops.c 1.201 (OpenBSD 8.0).

The usual way to grow the root filesystem is to grow it while it is
mounted read-only and then check it. fsck_ffs on the mounted root ends
with a reload of it (`MNT_RELOAD`), and `ffs_reload()` assumes, as its
comment says, that "important parameters (eg fs_ncg) are unchanged". It
copies the new superblock over the old one, then reads
`howmany(fs_cssize, fs_fsize)` fragments of the new, larger summary into
`fs_csp`, which was allocated at mount time for the old one, and fills
`fs_maxcluster` for the new `fs_ncg` groups. Both run past the end of the
allocation. Growing a 16G root to 64G (70 to 312 groups) and running
`fsck_ffs -y` on it panicked in `ffs_reload_vnode()`, then or at the
next boot when rc's `fsck -p` found the filesystem not clean.

How to repeat: boot from a root on a disk larger than the filesystem,
with / still read-only (single user), grow partition a and the
filesystem with growfs past 128 groups, run `fsck_ffs -y` on the root.

Suggested fix: have `ffs_reload()` refuse with an error when `fs_ncg`,
`fs_cssize` or `fs_size` of the superblock on disk differ from the
mounted one (the caller must then reboot), or reallocate `fs_csp` for the
new size. `try/mount_growfs` works around it: it checks the grown
filesystem through a second partition over the same sectors, which
fsck_ffs does not take for the root and does not reload, and restarts.
