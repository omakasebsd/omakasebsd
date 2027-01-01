use strict;
use warnings;
use IPC::Open2;

@ARGV == 2 && $ARGV[1] =~ /\A(?:apply|verify)\z/ or die "invalid boot phase\n";
my $apply = $ARGV[1] eq 'apply';
my $suffix = $apply ? 'update' : 'boot';
$ARGV[0] =~ /\Adevvm-build-[A-Za-z0-9]+-\Q$suffix\E\z/ or die "invalid VM name\n";
$| = 1;
my $pid = open2(my $out, my $in, 'doas', 'vmctl', 'console', $ARGV[0]);
my $buffer = '';
sub expect {
    my ($pattern, $seconds) = @_;
    local $SIG{ALRM} = sub { die "update console deadline\n" };
    alarm $seconds;
    until ($buffer =~ s/.*?$pattern//s) {
        sysread($out, my $chunk, 4096) or die "update console closed\n";
        print $chunk;
        $buffer = substr($buffer . $chunk, -8192);
        die "update guest failed\n" if $buffer =~ /DEVVM-FAILED|panic:|ddb>/;
    }
    alarm 0;
}
sub send_line {
    for (split //, "$_[0]\r") { print $in $_; select undef, undef, undef, 0.01; }
}
expect(qr/boot> /, 60);
send_line('boot -s');
expect(qr/Enter pathname of shell.*?: /s, 180);
send_line('');
expect(qr/# /, 30);
if ($apply) {
    send_line(q{(fsck -p && mount -uw / && mount -a -t nonfs && (swapctl -a /dev/sd0b || :) && (listed=$(swapctl -l) && printf '%s\n' "$listed" | grep -Eq '^/dev/sd0b[[:blank:]]') && ulimit -d unlimited && (cd /dev && sh MAKEDEV cd0) && mount -t cd9660 -o ro /dev/cd0c /mnt && sh -e /mnt/apply-updates && umount /mnt && sync) && echo DEVVM-""UPDATE-COMPLETE || echo DEVVM-""FAILED; halt -p});
    expect(qr/DEVVM-UPDATES-APPLIED/, 3600);
} else {
    send_line(q{(fsck -p && mount -a -r -t nonfs && test -s /var/db/devvm-updates/policy && sha256 -C /var/db/kernel.SHA256 /bsd) && echo DEVVM-""UPDATE-COMPLETE || echo DEVVM-""FAILED; halt -p});
}
expect(qr/DEVVM-UPDATE-COMPLETE/, 60);
expect(qr/syncing disks[^\n]* done/, 120);
close $in;
alarm 60;
waitpid($pid, 0);
alarm 0;
