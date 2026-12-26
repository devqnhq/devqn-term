#!/bin/bash
# Starts servers for the end-to-end tests on this computer. For test machines only: it adds a user with a known password.
set -u
cd "$(dirname "$0")/.." || exit 1
pkill -x pure-ftpd; pkill -f 'sshd.*2299'; pkill -f 'sshd.*2298'; pkill -f 'Xvnc :7'; pkill -f 'e2e-serial'; pkill xrdp; sleep 1
id tester >/dev/null 2>&1 || useradd -m -s /bin/bash tester
echo tester:test123 | chpasswd
rm -rf /home/tester/{.ssh,site,e2e}; mkdir -p /run/sshd; ssh-keygen -A >/dev/null
# Everything listens on this computer only: the password is known
common=(-o ListenAddress=127.0.0.1 -o PasswordAuthentication=yes -o UsePAM=yes -o X11Forwarding=yes -o X11UseLocalhost=yes -o GatewayPorts=no -o 'Subsystem=sftp internal-sftp')
/usr/sbin/sshd -p 2299 "${common[@]}"
/usr/sbin/sshd -p 2298 "${common[@]}" -o PidFile=/run/sshd-2298.pid
[ -f /etc/ssl/private/pure-ftpd.pem ] || { mkdir -p /etc/ssl/private; openssl req -x509 -nodes -newkey rsa:2048 -days 30 \
  -subj /CN=test -keyout /tmp/k.pem -out /tmp/c.pem 2>/dev/null; cat /tmp/k.pem /tmp/c.pem > /etc/ssl/private/pure-ftpd.pem; chmod 600 /etc/ssl/private/pure-ftpd.pem; rm -f /tmp/k.pem /tmp/c.pem; }
pure-ftpd -S 127.0.0.1,2121 -B -j -E -Y 1 -l unix -p 30000:30100
mkdir -p /tmp/e2e-vnc; echo vncpass | vncpasswd -f > /tmp/e2e-vnc/pw
(setsid Xvnc :7 -rfbport 5907 -localhost -PasswordFile /tmp/e2e-vnc/pw -geometry 640x480 >/dev/null 2>&1 &)
(sleep 1; cd /tmp && DISPLAY=:7 setsid xterm -geometry 80x24+0+0 >/dev/null 2>&1 &)
# A serial line whose other end repeats what it gets
cat > /tmp/e2e-serial.py <<'PY'
import os, pty, tty
a, b = pty.openpty()
tty.setraw(a); tty.setraw(b)
if os.path.lexists('/tmp/e2e-serial'): os.unlink('/tmp/e2e-serial')
os.symlink(os.ttyname(b), '/tmp/e2e-serial')
line = b''
while True:
    line += os.read(a, 100)
    if b'\r' in line: os.write(a, b'got-' + line.strip() + b'\r\n'); line = b''
PY
(setsid python3 /tmp/e2e-serial.py >/dev/null 2>&1 &)
mkdir -p /tmp/e2e-www; printf from-the-service > /tmp/e2e-www/index.html
pkill -f 'http.server 18080'; (setsid python3 -m http.server 18080 --bind 127.0.0.1 -d /tmp/e2e-www >/dev/null 2>&1 &)
if python3 -c 'import pyftpdlib' 2>/dev/null; then
  pkill -f e2e/caseless.py; rm -rf /tmp/e2e-caseless; mkdir -p /tmp/e2e-caseless
  (setsid python3 e2e/caseless.py >/dev/null 2>&1 &)
fi
if command -v xrdp >/dev/null; then sed -i -E 's#^port=(3389|3390)$#port=tcp://127.0.0.1:3390#' /etc/xrdp/xrdp.ini; rm -f /run/xrdp/*.pid /var/run/xrdp*.pid; (xrdp-sesman; xrdp) >/dev/null 2>&1; fi
sleep 2
