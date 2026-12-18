# Installing an OmakaseBSD server on DigitalOcean

**Use a new Droplet and an empty Volume.
Installation overwrites both.**

Tested on a Basic amd64 Droplet with one vCPU, 1 GiB RAM, 25 GiB disk and a temporary 3 GiB Volume.
Smaller sizes are untested. 

This guide was tested with OmakaseBSD v80-20261216 and OpenBSD 8.0 (amd64). Commands and filenames refer to these versions. Newer releases may require adjustments.

## 1. Prepare your computer

Run the following commands in Terminal on your Mac or Linux computer.

### Prepare an SSH key

You will use an SSH key to connect securely to your server.

You can reuse an existing SSH key or create a dedicated one for
this server. A dedicated key makes it easier to replace or revoke
access independently.

Check for existing public keys:

```sh
ls ~/.ssh/*.pub
```

If you see a list of files, you can reuse one of the corresponding
key pairs. If no files are found, create a new key.

This guide uses `~/.ssh/do-server` as an example. If you choose
another filename, substitute it throughout the guide.

To create a new key, run:

```sh
mkdir -p -m 700 ~/.ssh
ssh-keygen -t ed25519 -f ~/.ssh/do-server
```

Enter a strong, unique passphrase when prompted and confirm it.
Save it in your password manager. You will need it when connecting
to the server.

If asked to overwrite an existing key, answer `no` and choose
another filename.

This creates two files:

| File | Purpose |
| --- | --- |
| `~/.ssh/do-server` | Private key. Keep it on your computer. Never share it. |
| `~/.ssh/do-server.pub` | Public key. You will add it to DigitalOcean and the OmakaseBSD installer. |

Display your public key:

```sh
cat ~/.ssh/do-server.pub
```

The output is a single line starting with `ssh-ed25519` for a key
generated using the command above. You can display it again whenever
you need to copy it.

Display its fingerprint:

```sh
ssh-keygen -lf ~/.ssh/do-server.pub
```

In Step 7, you will use this command to verify that the correct
public key was installed on your server.

### Download the OpenBSD installer

DigitalOcean does not offer OmakaseBSD as a standard operating
system. We will first boot a small OpenBSD installer called
*miniroot*, then use it to start the OmakaseBSD installer.

Create a working directory:

```sh
mkdir -p ~/Downloads/omakasebsd
cd ~/Downloads/omakasebsd
```

Download the OpenBSD 8.0 installer for amd64:

```sh
curl -fLO https://cdn.openbsd.org/pub/OpenBSD/8.0/amd64/miniroot80.img
```

### Verify the download

Calculate the SHA-256 checksum of the downloaded file.

**macOS**

```sh
shasum -a 256 miniroot80.img
```

**Linux**

```sh
sha256sum miniroot80.img
```

Open the [official OpenBSD checksums](https://cdn.openbsd.org/pub/OpenBSD/8.0/amd64/SHA256)
and find the line containing `miniroot80.img`.

Compare the entire checksum with the one displayed in your terminal.
They must match exactly. If they differ, do not continue.

You are now ready to upload `miniroot80.img` from your
`Downloads/omakasebsd` directory to DigitalOcean.

## 2. Create a DigitalOcean Droplet

A Droplet is DigitalOcean's name for a virtual server.

### Upload the OpenBSD installer

Sign in to the [DigitalOcean Control Panel](https://cloud.digitalocean.com/).

1.  Open **Backups & Snapshots → Custom Images**.
2. Click **Upload an Image**.
3. Select `miniroot80.img` from your `Downloads/omakasebsd` directory.
4. Configure the image:

| Setting | Value |
| --- | --- |
| Region | Amsterdam (AMS3) |
| Distribution | Other |
| Name | openbsd-80-miniroot |

Scroll down inside the **Select Distribution** dropdown
to find **Other**. The remaining options may be hidden
without a visible scrollbar.

5. **Add Custom Image** and wait until the image is available.

DigitalOcean's [Custom Image requirements](https://docs.digitalocean.com/products/custom-images/how-to/upload/)
assume a preconfigured operating system. We are uploading
an installer instead, so initial access will be through
the Recovery Console rather than SSH.

### Create the Droplet

1. Click **Create → Droplet**.
2. Select the same region as your uploaded image.
3. Under **Choose an image**, select **Custom Images** and
   choose `openbsd-80-miniroot`.
4. Configure your Droplet using the following example:

| Setting | Value |
| --- | --- |
| Region | Amsterdam (AMS3) |
| Droplet type | Basic |
| CPU | 1 vCPU, amd64 |
| Memory | 1 GiB |
| Disk | 25 GiB |
| Public IPv4 | Enabled |
| Additional Volumes | None |
| Hostname | omakase-server |

5. Under authentication, select **SSH Key**. If your key is already registered with DigitalOcean, select it. Otherwise, click **Add SSH Key**.

   To display your public key, run on your computer:

   ```sh
   cat ~/.ssh/do-server.pub
   ```

   Copy the entire output into DigitalOcean, give the key a recognizable name and select this key.

6. Unselect "Improved Metrics and monitoring"
7. Click **Create Droplet**, wait for the droplet to start and note its public IPv4 address.

You will need to enter your public key again during installation.
The OpenBSD miniroot does not automatically import it from DigitalOcean.

### Configure the firewall (optional)

Open **Networking → Firewalls** and create a firewall.

Accept the default rules:

| Direction | Protocol | Port | Source or destination |
| --- | --- | --- | --- |
| Inbound | TCP | 22 (SSH) | All sources |
| Outbound | All | All | All destinations |

Choose name for your firewall, apply the firewall to your new Droplet and click **Create Firewall**.

You can adjust these rules later as you deploy your services.

### Open the Recovery Console

The Recovery Console lets you interact with the server before
networking and SSH are configured.

1. Open your Droplet in the control panel.
2. Go to **Settings → Recovery Console**.
3. Click **Launch Console**.
4. At the OpenBSD installer prompt, choose `S` to open a shell.

### Identify the server disk

The first command shows only disk messages from the latest boot because
`dmesg` can retain messages from earlier boots.

In the OpenBSD shell, run:

```sh
dmesg | sed -n '/^OpenBSD/h; /^sd/H; $ { x; /^OpenBSD/p; }'
```

```sh
sysctl hw.disknames
```

Identify the 25 GiB VirtIO disk. This is your server's primary disk. Most probably it is called `sd0`.

The output of the second command will look similar to:

```text
hw.disknames=sd0:0123456789abcdef,sd1:
```

In this example, `sd0` is the primary disk and
`0123456789abcdef` is its unique disk identifier (DUID).

Write down the identifier. You will need it to recognize the
primary disk after attaching the installer Volume.

Ignore the small read-only disk provided by DigitalOcean.

**Disk names can change after a reboot. Always identify disks
by their size, type and identifier before writing to them.**

## 3. Create the installer Volume

We need a temporary second disk to hold the OmakaseBSD installation
files while the installer erases the Droplet's primary disk.

### Create and attach the Volume

In the DigitalOcean Control Panel:

1. Open **Volumes Block Storage** and click **Create Volume**.
2. Select **Create new**.
3. Configure the Volume:

| Setting | Value |
| --- | --- |
| Size | 3 GiB |
| Configuration | Manually Format & Mount |
| Droplet | omakase-server |
| Name | oma-install |

4. Click **Create Volume**.

Leave the Volume unformatted and unmounted.

### Identify both disks

Return to the Recovery Console and restart OpenBSD:

```sh
reboot
```

At the installer prompt, choose `S` again.

Run:

```sh
dmesg | sed -n '/^OpenBSD/h; /^sd/H; $ { x; /^OpenBSD/p; }'
```

```sh
sysctl hw.disknames
```

You should now see three disks:

| Disk | Size | Purpose |
| --- | --- | --- |
| sd0 | 3 GiB | Temporary installer Volume |
| sd1 | 25 GiB | Primary server disk |
| sd2 | Small | Read-only device, ignore it |

Disk names may differ. Confirm that the primary disk's DUID
matches the identifier recorded in Step 2.

### Shut down the Droplet

Run:

```sh
halt -p
```

Wait for OpenBSD to halt. 

Power off the droplet, using **Turn Off** in the DigitalOcean Control Panel.

**Wait** until the Droplet status is **Offline** before continuing (up to 10 minutes)!

## 4. Download OmakaseBSD

We will temporarily boot DigitalOcean's Linux recovery environment
to download the OmakaseBSD installer and write it to the Volume.

### Boot from the Recovery ISO

In the DigitalOcean Control Panel:

1. Open your Droplet and go to **Settings → Recovery mode**.
2. Click **Edit**.
3. Select **Boot from Recovery ISO** and click **Save**.
4. Turn on the Droplet.
5. Open **Settings → Recovery Console → Launch Console**.
6. Wait for the recovery menu to appear.
7. Choose **Interactive Shell** (option `6`).

Leave the disks unmounted.

### Identify the installer Volume

The Linux recovery environment uses different disk names from
OpenBSD. Identify the disks again before proceeding.

Run:

```sh
lsblk -o NAME,TYPE,SIZE,RO,MODEL,SERIAL,MOUNTPOINTS
```

Identify the disks by their size and model.

| NAME (example) | Size | Purpose |
| --- | --- | --- |
| `sda` | 3G | Temporary installer Volume |
| `vda` | 25G | Primary server disk |

Device names may differ on your server.

Confirm that the installer Volume is writable (`RO` is `0`)
and has no mounted partitions.

**The following installation steps will overwrite the temporary
Volume. Never write the installation image to the primary disk.**

### Download and write the OmakaseBSD installer

In the recovery shell, specify the
[OmakaseBSD release](https://github.com/omakasebsd/omakasebsd/releases/tag/v80-20261216)
to download:

```sh
base=https://github.com/omakasebsd/omakasebsd/releases/download/v80-20261216
```

Display the official checksums for this release:

```sh
curl -fsSL "$base/SHA256"
```

Find the line containing `omakasebsd80.img`. Take a screenshot or copy the checksum for later comparison. You will use its
checksum to verify the installation image after writing it
to the Volume.

Set the path to your temporary Volume. Replace `oma-install`
if you chose a different Volume name.

```sh
vol=/dev/disk/by-id/scsi-0DO_Volume_oma-install
```

Confirm which disk the Volume points to:

```sh
readlink -e "$vol"
```

The output should match the device identified earlier
(`/dev/sda` in our example).

If nothing is displayed or the device does not match,
stop here. Check the Volume name and disk assignments.

Download the installation image directly to the temporary Volume.

**This command overwrites the contents of the Volume.**

```sh
test -b "$vol" && curl -fL "$base/omakasebsd80.img" -o "$vol" -w '\nDownloaded %{size_download} bytes\n'
```

Wait for the download to finish. 
**Note the exact number of bytes** displayed at the end of the download. You will need it in the next step.

If the command reports an error or displays nothing, stop here.

Flush any remaining writes to disk:

```sh
sync
```

### Verify the installation image

Replace `NUMBER_OF_BYTES` with the number displayed at the
end of the download.

```sh
head -c NUMBER_OF_BYTES "$vol" | sha256sum
```

For example, if the download reported 2038431744 bytes:

```sh
head -c 2038431744 "$vol" | sha256sum
```

Compare the resulting checksum with the official checksum
for `omakasebsd80.img` recorded earlier.

They must match exactly. If they differ, do not continue.

### Boot from the hard drive

Shut down the recovery environment:

```sh
poweroff
```

Wait until the Droplet status is **Offline**.

In the DigitalOcean Control Panel:

1. Open **Settings → Recovery mode**.
2. Click **Edit**.
3. Select **Boot from Hard Drive** and click **Save**.
4. Turn on the Droplet.
5. Open **Settings → Recovery Console → Launch Console**.

You should see the OpenBSD installer prompt again.

## 5. Start the OmakaseBSD installer

The DigitalOcean bootloader can start the system from the primary
disk, but cannot directly boot from the attached Volume.

To work around this, we will replace the OpenBSD installer kernel
on the primary disk with the OmakaseBSD installer kernel from
the Volume.

The installer will then run entirely in memory, allowing us to
install OmakaseBSD on the primary disk.

### Identify the disks

At the OpenBSD installer prompt, choose `S` to open a shell.

Check the disks again:

```sh
dmesg | sed -n '/^OpenBSD/h; /^sd/H; $ { x; /^OpenBSD/p; }'
```

```sh
sysctl hw.disknames
```

You should see the following disks:

| Disk (example) | Size | Purpose |
| --- | --- | --- |
| `sd0` | 3 GiB | OmakaseBSD installer Volume |
| `sd1` | 25 GiB | Primary server disk |
| `sd2` | Small | Read-only device, ignore it |

Confirm that the primary disk's DUID matches the one recorded
in Step 2. Record the installer Volume's DUID as well.

### Assign disk names

For convenience, define two variables in the shell.
Replace the disk names below if yours differ.

```sh
p=sd1
```

```sh
v=sd0
```

- `p` represents the primary server disk.
- `v` represents the installer Volume.

Use the same shell session throughout this section so that these
variables remain available.

### Mount both disks

Verify your variable assignments:

```sh
echo "$p $v"
```

In our example, the expected output is `sd1 sd0`.

Create the device files needed to access both disks:

```sh
(cd /dev && sh MAKEDEV "$p" "$v")
```

Create a second mount point if it does not already exist:

```sh
test -d /mnt2 || mkdir /mnt2
```

Mount both filesystems in read-only mode:

```sh
mount -r /dev/${v}a /mnt2
```

```sh
mount -r /dev/${p}a /mnt
```

Check the mounted filesystems:

```sh
mount
```

Confirm that both filesystems are mounted read-only:

| Mount point | Purpose |
| --- | --- |
| `/mnt2` | Volume containing the OmakaseBSD installer |
| `/mnt` | Primary disk containing the OpenBSD installer |


### Check the installer files

Verify that both disks contain the expected files:

```sh
ls -l /mnt/boot /mnt/bsd /mnt2/bsd /mnt2/8.0/amd64/base80.tgz
```

| File | Purpose |
| --- | --- |
| `/mnt/boot` | OpenBSD bootloader |
| `/mnt/bsd` | Original OpenBSD installer kernel |
| `/mnt2/8.0/amd64/base80.tgz` | Operating system installation files |
| `/mnt2/bsd` | OmakaseBSD installer kernel |

The OpenBSD installer occupies a small filesystem on the primary
disk. Check that it has enough free space to accommodate the
slightly larger OmakaseBSD kernel.

```sh
df -k /mnt
```

For the versions used in this guide, confirm that the `Avail`
column shows at least 100 (KiB). Otherwise, stop here.

Verify that the original installer kernel matches the stock
OpenBSD kernel included in the OmakaseBSD image:

```sh
sha256 /mnt/bsd /mnt2/8.0/amd64/bsd.rd
```

Both checksums must match. If any file is missing or the
checksums differ, stop here.

### Prepare to replace the installer kernel

Save the checksums of the OmakaseBSD installer kernel and
the original bootloader. We will use them to verify the copy.

```sh
k=$(sha256 -q /mnt2/bsd)
```

```sh
b=$(sha256 -q /mnt/boot)
```

Remount the primary filesystem with write access:

```sh
umount /mnt && mount -w /dev/${p}a /mnt
```

Verify the result:

```sh
mount
```

Confirm that `/mnt` is now writable (the `read-only` flag
has disappeared) and `/mnt2` remains read-only.

### Replace the installer kernel

**The following command overwrites the original OpenBSD installer
kernel on the primary disk. Check the command carefully before
pressing Enter.**

Copy the OmakaseBSD installer kernel to the primary disk:

```sh
dd if=/mnt2/bsd of=/mnt/bsd bs=65536 conv=notrunc
```

Wait for the copy to finish without errors, then flush pending
writes to disk:

```sh
sync
```

Remount the primary filesystem in read-only mode:

```sh
umount /mnt && mount -r /dev/${p}a /mnt
```

Verify that the new kernel was copied correctly and the
bootloader remains unchanged:

```sh
test -n "$k" && test "$k" = "$(sha256 -q /mnt/bsd)" && echo KERNEL_OK
```

```sh
test -n "$b" && test "$b" = "$(sha256 -q /mnt/boot)" && echo BOOT_OK
```

Expected output:

```text
KERNEL_OK
BOOT_OK
```

If either message is missing or any command reports an error,
stop here. Do not reboot.

### Boot the OmakaseBSD installer

Unmount both filesystems and restart the Droplet:

```sh
umount /mnt && umount /mnt2 && reboot
```

Do not press any keys during startup. Wait until the following
prompt appears:

```text
Press RETURN to install OmakaseBSD
```

## 6. Install OmakaseBSD

### Verify the installation disks

Before starting the installation, check the disk names one last
time. The new installer may have assigned them differently.

At the installer menu, choose `S` to open a shell.

Run:

```sh
dmesg | sed -n '/^OpenBSD/h; /^sd/H; $ { x; /^OpenBSD/p; }'
```

```sh
sysctl hw.disknames
```

Compare the disk identifiers with those recorded in Step 5.

| Disk (example) | Size | Purpose |
| --- | --- | --- |
| `sd0` | 3 GiB | Installer Volume |
| `sd1` | 25 GiB | Installation destination |
| `sd2` | Small | Read-only device, ignore it |

Check that neither the primary disk nor the installer Volume
is mounted:

```sh
mount
```

Return to the installer:

```sh
exit
```

### Start the installation

After exiting the shell, you will return to the installer menu:

```text
(O)makaseBSD, (I)nstall, (U)pgrade, (A)utoinstall or (S)hell? [O]
```

Press **Return** to accept the default option, OmakaseBSD.

Do not choose `I`, which starts the standard OpenBSD installation.

### Configure your server

Press **Return** to accept the default answer shown in square
brackets, or enter your own answer.

You can cancel the installation at any prompt with **Ctrl+C**.

| Installer prompt | Example answer | Notes |
| --- | --- | --- |
| Keyboard layout? | `default` | Type `?` to list available layouts. |
| Install a desktop or a server? | `server` | |
| Hostname of this server? | `omakase-server` | Choose your own hostname. |
| IPv4 address for vio0? | `autoconf` | DigitalOcean assigns a fixed public IP for the lifetime of the Droplet. |
| Your login name? | `ops` | Choose a lowercase username for your administrator account. |
| Public ssh key? | Your public SSH key | See instructions below. |
| Unlock at boot on the console, or /data over ssh? | `ssh` | Allows unattended boot. See below. |
| Password? | A strong, unique password | Used for your account, root and encrypted storage. |
| Which disk do you want to install to? | `sd1` | Select the primary disk identified at the beginning of this step. |
| Put /data on a disk of its own or on part of sd1? | `sd1` | Use the same primary disk. Do not accept the default `sd2`. |
| Confirm erasure? | `yes` | Verify the destination before confirming. |

### Enter your SSH public key

On your computer, display the public key created in Step 1:

```sh
cat ~/.ssh/do-server.pub
```

Copy the entire line beginning with `ssh-ed25519` and paste it
into the Recovery Console. Do not copy the terminal prompt.

Example:

```text
ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAA...
```

Before pressing Return, verify that the pasted key matches
the original.

Do not accept the default `none` if you intend to access
your server over SSH.

### Choose the encryption method

OmakaseBSD offers two encryption options:

| Option | Encryption | After a reboot |
| --- | --- | --- |
| `console` (default) | Entire disk | Enter the passphrase in the Recovery Console to boot. |
| `ssh` | Only `/data` | The server boots automatically. Unlock `/data` over SSH when needed. |

This guide assumes you selected `ssh` to allow unattended reboots.

## 7. Connect to your server

### Log in through the Recovery Console

At the login prompt, enter the username and password you
created during installation.

In our example, the username is `ops`.

### Verify network connectivity

Check that DNS resolution works:

```sh
host cdn.openbsd.org
```

The output should contain one or more IP addresses.

If the command fails, see [Troubleshooting](#10-troubleshooting).

### Verify your SSH keys

Display the fingerprint of the public key installed on the server:

```sh
ssh-keygen -lf ~/.ssh/authorized_keys
```

Compare it with the fingerprint of your public key on your computer:

```sh
ssh-keygen -lf ~/.ssh/do-server.pub
```

Both fingerprints must match.

Now, in the Recovery Console, display the server's SSH host
key fingerprint:

```sh
ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub
```

You will use this fingerprint to verify the server's identity
when connecting for the first time.

### Connect over SSH

On your computer, open Terminal and run the following command.
Replace `ops` with your chosen username and `SERVER_IP` with the public IPv4 address of your Droplet.

```sh
ssh -i ~/.ssh/do-server -o IdentitiesOnly=yes -o HostKeyAlgorithms=ssh-ed25519 ops@SERVER_IP
```

When connecting for the first time, SSH will display the server's
host key fingerprint.

Compare it with the fingerprint displayed in the Recovery Console.
If they match, type `yes` and press **Return**. If they differ,
stop and investigate.

Enter your SSH private key passphrase when prompted.

Once connected, you should see your server's shell prompt:

```text
omakase-server$
```

You can now manage your server from your computer without
using the Recovery Console.

## 8. Unlock encrypted storage

If you selected `ssh` during installation, only the `/data`
partition is encrypted. The server boots automatically, but
you must unlock `/data` after each restart.

**Do not store files in `/data` until you have confirmed that
the encrypted partition is mounted. Otherwise, they will be
written to the unencrypted system disk.**

### Unlock the partition

Run the following command in your SSH session:

```sh
doas unlock-data
```

OpenBSD uses `doas` to run administrative commands, similar
to `sudo` on Linux.

You may be prompted for two passwords:

| Prompt | What to enter |
| --- | --- |
| `doas (...) password:` | Your administrator account password |
| `Passphrase:` | Your encrypted storage passphrase |

**Both are the password you created during installation
in Step 6.** Your SSH private key passphrase is unrelated.

After a successful unlock, you should see:

```text
/data is unlocked and mounted.
```

### Verify the mount

```sh
mount | grep ' on /data '
```

Expected output will look similar to:

```text
/dev/sd3a on /data type ffs (local, nodev, nosuid)
```

The device name may differ. If nothing is displayed, the
partition is not mounted. Do not write files to it.

Check the available storage:

```sh
df -h /data
```

You can now use `/data` to store sensitive files.	
## 9. Remove the installer Volume

The installer Volume is no longer needed once OmakaseBSD
has been installed on the primary disk.

### Shut down the server

In your SSH session, run:

```sh
doas halt -p
```

Wait until the Droplet is **Offline** in the DigitalOcean
Control Panel.

### Detach the Volume

1. Open **Volumes Block Storage**.
2. Locate the `oma-install` Volume.
3. Select **Detach** from its action menu.
4. Confirm the detachment.

Do not delete the Volume yet.

### Start the server

Turn on the Droplet and wait for it to boot.

Reconnect over SSH as described in Step 7 and unlock `/data`
as described in Step 8.

If the server starts successfully and your encrypted storage
is accessible, you can delete the `oma-install` Volume.



### Clean up

Delete the temporary installer Volume and the OpenBSD Custom
Image if you no longer need them, to avoid unnecessary storage
charges.

Your OmakaseBSD server is ready to use.

## 10. Troubleshooting

### Network connectivity fails after installation

OmakaseBSD v80-20261216 may save a static IPv4 address
even when `autoconf` was selected during installation.

Typical symptoms include:

```text
fw_update: failed.
syspatch: cdn.openbsd.org: no address associated with name
```

Log in through the Recovery Console and check the network
configuration:

```sh
cat /etc/hostname.vio0
```

If you selected `autoconf` during installation but the first
line contains a static IPv4 address, restore DHCP:

```sh
doas ifconfig vio0 inet autoconf
```

Check whether DNS resolution now works:

```sh
host cdn.openbsd.org
```

If successful, make the change permanent.

Back up the original configuration:

```sh
doas cp -p /etc/hostname.vio0 /root/hostname.vio0.before
```

Edit the configuration:

```sh
doas vi /etc/hostname.vio0
```

1. Move the cursor to the line containing the static IPv4 address.
2. Press `cc` to replace the entire line.
3. Type `inet autoconf`.
4. Press **Esc**.
5. Type `:wq` and press **Return** to save and exit.

Verify the result:

```sh
cat /etc/hostname.vio0
```

For the configuration used in this guide, the output should be:

```text
inet autoconf
inet6 autoconf
```
### Pasting text into the Recovery Console

The DigitalOcean Recovery Console may occasionally alter pasted
text, including reversing uppercase and lowercase letters or
inserting unexpected characters.

Always check pasted commands and SSH public keys before pressing
Return. Paste one command at a time.

If the pasted text is incorrect, press **Ctrl+U** to clear the
line and try again. If the problem persists, type the command
manually.

Pay particular attention when entering passwords, as the
characters are not displayed on screen.

### The installer kernel verification fails

If either `KERNEL_OK` or `BOOT_OK` is missing in Step 5,
keep the Recovery Console open and do not reboot.

Check the disk assignments, available space and any errors
reported during the copy before attempting recovery.

### The server fails to boot after detaching the Volume

Power off the Droplet and reattach the original installer
Volume.

Confirm that **Boot from Hard Drive** is selected and start
the Droplet again.

Keep the Volume until the problem is resolved.

### The encrypted partition fails to unlock

If you see:

```text
softraid0: incorrect key or passphrase
```

Check your keyboard layout and Caps Lock state.

The initial encryption passphrase is the password you created
during installation in Step 6, not your SSH key passphrase.

Check whether the encrypted partition is already mounted:

```sh
mount | grep ' on /data '
```

Check whether an encrypted volume is already attached:

```sh
doas bioctl softraid0
```

If `/data` is unmounted and no CRYPTO volume is attached,
try unlocking it again:

```sh
doas unlock-data
```

If the volume is already attached or the system reports
filesystem errors, stop and investigate before retrying.
