# An FTP server like those on Windows: it does not tell "A" from "a", and hides names that start with a dot.
import os
from pyftpdlib.authorizers import DummyAuthorizer
from pyftpdlib.handlers import FTPHandler
from pyftpdlib.servers import FTPServer
from pyftpdlib.filesystems import AbstractedFS
class CI(AbstractedFS):
    "Like a server on Windows: keeps the case of names, but does not tell them apart by it"
    def ftp2fs(self, p):
        real=self.root
        for part in self.ftpnorm(p).strip('/').split('/'):
            if not part: continue
            try: m=[n for n in os.listdir(real) if n.lower()==part.lower()]
            except OSError: m=[]
            real=os.path.join(real, m[0] if m else part)
        return real
    def realpath(self,p): return p
    def listdir(self,p): return [n for n in os.listdir(p) if not n.startswith(".")]
a=DummyAuthorizer(); a.add_user('u','p','/tmp/e2e-caseless',perm='elradfmwMT')
FTPHandler.authorizer=a; FTPHandler.abstracted_fs=CI
FTPServer(('127.0.0.1',2122),FTPHandler).serve_forever()
