"""Tells GPUI that windows here may draw their own frame, as a desktop with a compositing window manager does."""
from Xlib import X, Xatom, display

d = display.Display()
root = d.screen().root
root.change_property(d.intern_atom("_NET_SUPPORTED"), Xatom.ATOM, 32, [d.intern_atom("_GTK_FRAME_EXTENTS")])
root.change_property(d.intern_atom("_NET_SUPPORTING_WM_CHECK"), Xatom.WINDOW, 32, [root.id])
d.set_close_down_mode(X.RetainPermanent)
d.sync()
d.close()
