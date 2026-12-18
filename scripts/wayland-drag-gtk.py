"""GTK 4 peer for the isolated Wayland drag smoke test."""

import os
import sys
import tempfile

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, GLib, GObject, Gtk

config = tempfile.TemporaryDirectory()
os.environ["XDG_CONFIG_HOME"] = config.name
Gtk.init()
loop = GLib.MainLoop()
window = Gtk.Window()
window.set_decorated(False)
window.set_default_size(320, 240)
window.connect("close-request", lambda *_: loop.quit())
payload = "你好 Plico" * 16384
complete = False


def received(target, value, x, y):
    global complete
    complete = value == payload
    if not complete:
        print("unexpected GTK text", len(value), repr(value[:20]), repr(value[-20:]), flush=True)
    if complete:
        window.set_title("ReceivedByGtk")
    return complete


def finished(source, drag, delete_data):
    global complete
    complete = not delete_data and drag.get_selected_action() == Gdk.DragAction.COPY
    if complete:
        window.set_title("TransferComplete")


if sys.argv[1] == "sender":
    window.set_title("DragSender")
    drag = Gtk.DragSource()
    drag.set_actions(Gdk.DragAction.COPY)
    drag.set_content(Gdk.ContentProvider.new_union([
        Gdk.ContentProvider.new_for_bytes("text/plain;charset=utf-8", GLib.Bytes.new(payload.encode())),
        Gdk.ContentProvider.new_for_bytes("text/html", GLib.Bytes.new(b"<b>Plico</b>")),
    ]))
    drag.connect("drag-end", finished)
    window.add_controller(drag)
else:
    window.set_title("DragReceiver")
    drop = Gtk.DropTarget.new(GObject.TYPE_STRING, Gdk.DragAction.COPY)
    drop.connect("drop", received)
    window.add_controller(drop)

window.present()
loop.run()
if not complete:
    sys.exit("GTK did not complete the transfer")
