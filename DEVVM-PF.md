# Manage the devvm firewall on OpenBSD

Use a **dedicated host**. This is one policy for every `tap` interface, not
one per guest or user. Do not use it with unrelated taps, bridges, alternate
routing domains, custom vmd local prefixes or extra guest NICs. Use one
`vmctl start -L` interface and VM IDs below 256. The host administrator,
installed tools and host user are trusted; guest code is not. Never run a
checkout's scripts as root. Install a reviewed, root-owned system copy first.

## Reserve the hook once

Stop all guests, then `doas rcctl stop vmd`. From a console, review and back
up `/etc/pf.conf`. Reserve the name `devvm` exclusively for this tool. Put
these **first among filter rules**, before even `match`, `antispoof`, or
other anchors, after global options and tables:

    anchor "devvm" quick on tap all
    block drop quick on tap all

Keep existing host policy after these rules. Only loopback (`lo` or `lo0`)
may use `set skip`. Use `set ruleset-optimization none` if necessary to
preserve order. The second rule denies both directions if the anchor is
empty. Do not configure another loader for this anchor. Test the file with
`doas pfctl -nf /etc/pf.conf`, then have the administrator activate the
reviewed host policy. Ensure PF is enabled. Review existing states; wait
for old VM states to expire. The helper does not reload the main ruleset,
flush states, enable PF, or change routing, forwarding or NAT.

For external destinations the administrator must provide IPv4 forwarding
and a return route or suitable outbound NAT. For example, on a simple
single-uplink host with no other use of this prefix, review an outbound
rule **after** the hook and fallback:

    pass out on egress inet from 100.64.0.0/16 to any nat-to (egress) keep state (if-bound)

Review the rest of the policy for redirects, tunnels, proxies, floating
states or routes that could map public destinations to internal services.
Do not route internal systems on public space reachable via the uplink.
The helper cannot audit the site's upstream network. Do not expose guest
services through inbound NAT. Keep state on the correct interface.

## Install one mode

With vmd still stopped, choose **one**. Replace the documentation address
with the real IPv4 address of a trusted, dedicated HTTPS model gateway:

    doas /usr/local/bin/devvm pf install gateway 192.0.2.10 8443
    devvm pf check gateway

`check gateway` prints `ADDRESS PORT` on success. Only TCP to that literal
endpoint is allowed from guests. This is an explicit exception even for a
host or LAN address. The vmd shared network is not a valid gateway. There
is no DNS exception: use an IP certificate or a trusted guest hosts entry
matching the HTTPS certificate. Use a separate scoped token per sandbox;
do not expose an open proxy on the allowed socket.

Alternatively, **direct mode allows arbitrary public TCP/443 egress**:

    doas /usr/local/bin/devvm pf install direct
    devvm pf check direct

`check direct` succeeds silently. Use `devvm start NAME --direct` explicitly.
In the guest use `ignore dns` for `vio0` in `/etc/dhcpleased.conf` and
`nameserver 9.9.9.9` in `/etc/resolv.conf`; vmd's DHCP-advertised host DNS
is blocked. Only that public resolver gets
UDP/TCP port 53. Direct blocks host addresses, connected networks, broadcast,
private, shared, link-local and other special IPv4 ranges before allowing
DNS and TCP/443. It cannot enforce TLS or provider identity, prevent DNS over
HTTPS, or stop data exfiltration. Do not use direct with sensitive code.

Both modes allow host-initiated TCP/22 to guests with interface-bound state,
reject spoofed reverse paths and host source addresses, and default-deny
other IP traffic including IPv6. Local-interface DHCP is handled inside vmd.
The helper stores only mode and endpoint in `/etc/devvm-pf/policy` (root,
0644, directory 0755). It changes only the live `devvm` anchor and refuses
to take over a populated anchor on first install. Do not repurpose that name.
After checking the policy, start vmd (`doas rcctl start vmd`). Repeat the
install after reboot or loss of the anchor, with vmd stopped. Do not autostart
sandboxes. Changing modes or endpoints also requires stopping all guests and
vmd; never race that maintenance with another administrator or daemon start.

`check` runs as the normal user. One `doas` call to the root-owned
`/usr/local/libexec/devvm-pf verify gateway` (or `verify direct`) performs
all four read-only PF queries. The installed helper must match the checkout.
VM control still requires separate authorization. To reuse authentication
briefly, an administrator can use `permit persist` for those exact commands
in doas.conf. No passwordless rule or stored credential is needed. The helper
compares the entire live anchor with freshly rendered rules using the local
non-loading parser. The internal `devvm-pf start MODE doas vmctl start ...`
performs the same checks under a shared lock held through VM start; install
requires the exclusive lock. Checks are snapshots, not a watchdog. Never
change PF, skip flags or routing under running guests.

## Verify before transferring code

Run `sh test/devvm-pf.sh` as a normal user for mocked checks only. On the
actual host inspect `doas pfctl -sr` and `doas pfctl -a devvm -sr`. With
empty test guests confirm host SSH, DHCP and the allowed destination, then
verify denials using known listening test services on the host, LAN, a peer,
IPv6, unauthorized DNS, and public addresses outside the selected policy.
Check both permitted and denied traffic, not just connection timeouts.
Stop guests before fixing any discrepancies. A parser or live-rule mismatch
is a hard failure; do not bypass the check.
