"""Run a Studio program through the installed Flatpak UI on an X11 display.

Run with xvfb-run -a python3 packaging/linux/tests/test-installed-studio-http.py.
The application must be installed for the current Flatpak user. FLATPAK_USER_DIR
can point to an isolated installation. Requires X11 and XTest libraries.
"""
import ctypes as c
import http.server
import os
from pathlib import Path
import shlex
import signal
import subprocess
import tempfile
import threading
import time


def main():
    received = threading.Event()

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path != "/studio-test":
                self.send_error(404)
                return
            body = b"network-ok"
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            received.set()

        def log_message(self, *_):
            pass

    server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(prefix="potoo-studio-http-", dir="/tmp") as directory:
            root = Path(directory)
            data = root / "data/potoo-ide"
            data.mkdir(parents=True)
            source = (
                'programa {\n  inclua biblioteca ServicosWeb --> w\n'
                '  funcao inicio() {\n'
                f'    escreva(w.obter_dados("http://127.0.0.1:{server.server_port}/studio-test"))\n'
                '  }\n}'
            )
            escaped = source.replace("\\", "\\\\").replace("\n", "\\n")
            (data / "session.ini").write_text(
                "[session]\nclean-exit=false\ndocument-count=1\nactive-index=0\n"
                "project-root=\n[document-0]\npath=\nname=principal.por\nlanguage=portugol\n"
                f"contents={escaped}\nsaved-contents={escaped}\n",
                encoding="utf-8",
            )
            x11 = c.CDLL("libX11.so.6")
            xtest = c.CDLL("libXtst.so.6")
            x11.XOpenDisplay.restype = c.c_void_p
            x11.XFlush.argtypes = [c.c_void_p]
            xtest.XTestFakeMotionEvent.argtypes = [
                c.c_void_p, c.c_int, c.c_int, c.c_int, c.c_ulong
            ]
            xtest.XTestFakeButtonEvent.argtypes = [
                c.c_void_p, c.c_uint, c.c_int, c.c_ulong
            ]
            display = x11.XOpenDisplay(None)
            if not display:
                raise RuntimeError("An X11 display is required")

            # Flatpak sets its own XDG directories before starting the command.
            command = (
                f"export XDG_DATA_HOME={shlex.quote(str(root / 'data'))} "
                f"XDG_CONFIG_HOME={shlex.quote(str(root / 'config'))}; "
                "exec /app/bin/potoo-ide"
            )
            args = [
                "flatpak", "run", "--user", "--socket=x11", f"--filesystem={root}",
                "--env=DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent",
                "--env=GTK_USE_PORTAL=0", "--env=GTK_A11Y=none",
                "--env=GDK_BACKEND=x11", "--env=GSK_RENDERER=cairo",
                "--command=sh", "io.github.diegopn.potooide", "-c", command,
            ]
            with (root / "app.log").open("w") as log:
                process = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT,
                                           start_new_session=True)
                try:
                    time.sleep(7)
                    if process.poll() is not None:
                        raise RuntimeError("The installed application exited before opening")
                    # The default window places Run at this position on Xvfb.
                    xtest.XTestFakeMotionEvent(display, -1, 805, 23, 0)
                    xtest.XTestFakeButtonEvent(display, 1, 1, 0)
                    xtest.XTestFakeButtonEvent(display, 1, 0, 0)
                    x11.XFlush(display)
                    if not received.wait(15):
                        raise RuntimeError("The Studio program did not reach the HTTP server")
                    print("PASS: installed Studio program reached the local HTTP server")
                except Exception:
                    print((root / "app.log").read_text(errors="replace"))
                    raise
                finally:
                    if process.poll() is None:
                        os.killpg(process.pid, signal.SIGTERM)
                    process.wait(timeout=5)
    finally:
        server.shutdown()
        server.server_close()


if __name__ == "__main__":
    main()
