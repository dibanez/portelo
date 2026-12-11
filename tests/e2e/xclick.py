"""Clicks at x y, or drags from x y to x2 y2, on the X11 display $DISPLAY
through XTest.

The end-to-end tests use it where WebDriver cannot reach: inside the pages of
services, which are native child webviews, and for real HTML5 drag and drop.
"""

import ctypes
import sys
import time

x11 = ctypes.CDLL("libX11.so.6")
xtst = ctypes.CDLL("libXtst.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
display = ctypes.c_void_p(x11.XOpenDisplay(None))
if not display:
    sys.exit("cannot open the X display")


def move(x, y):
    xtst.XTestFakeMotionEvent(display, -1, int(x), int(y), 0)
    x11.XFlush(display)


def button(pressed):
    xtst.XTestFakeButtonEvent(display, 1, 1 if pressed else 0, 0)
    x11.XFlush(display)


x, y = float(sys.argv[1]), float(sys.argv[2])
move(x, y)
time.sleep(0.2)
button(True)
if len(sys.argv) >= 5:
    # Small steps, so GTK sees a drag start and the page gets dragover events.
    x2, y2 = float(sys.argv[3]), float(sys.argv[4])
    steps = 20
    for i in range(1, steps + 1):
        move(x + (x2 - x) * i / steps, y + (y2 - y) * i / steps)
        time.sleep(0.03)
    # Linger over the target with small moves: GTK only delivers the drop
    # once the page, in another process, has accepted a dragover there.
    for dx in (3, -3, 2, -2, 0):
        time.sleep(0.15)
        move(x2 + dx, y2)
    time.sleep(0.5)
else:
    time.sleep(0.1)
button(False)
x11.XCloseDisplay(display)
