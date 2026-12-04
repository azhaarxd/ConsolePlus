#!/usr/bin/python3
"""Reconnect Console+'s paired gamepad. Exit once Linux exposes its input device."""
import argparse
import os
import re
import signal
import struct
import sys
import time
from pathlib import Path

from gi.repository import Gio, GLib, GLibUnix

BLUEZ = "org.bluez"
PROPERTIES = "org.freedesktop.DBus.Properties"
DEVICE = "org.bluez.Device1"
ADAPTER = "org.bluez.Adapter1"


def gamepad_ready(address, devices):
    for block in devices.split("\n\n"):
        # A controller also exposes motion and touchpad event devices.
        keys = re.search(r"^B: KEY=(.+)$", block, re.M)
        if not keys:
            continue
        bitmap = 0
        for word in keys[1].split():
            bitmap = (bitmap << (8 * struct.calcsize("L"))) | int(word, 16)
        if not ((bitmap >> 0x130) & 1):  # BTN_SOUTH
            continue
        if f"u: uniq={address.lower()}" in block.lower().splitlines():
            return True
        # Any gamepad plugged in by USB will do too: one with a Guide-style button
        # (BTN_MODE) that isn't a keyboard claiming every key (KEY_Q).
        usb = re.search(r"^I: Bus=0003 ", block, re.M)
        if usb and (bitmap >> 0x13c) & 1 and not (bitmap >> 16) & 1:
            return True
    return False


class Reconnect:
    def __init__(self, address):
        self.address = address
        self.bus = None
        self.loop = GLib.MainLoop()
        self.previous = None
        self.last_reset = -60
        self.failures = 0
        self.stale = False
        self.request = Gio.Cancellable()
        self.reset_path = None

    def status(self, value):
        if value != self.previous:
            print(value, flush=True)
            self.previous = value

    def later(self, seconds):
        GLib.timeout_add_seconds(seconds, self.attempt)
        return GLib.SOURCE_REMOVE

    def call(self, path, interface, method, args=None):
        return self.bus.call_sync(BLUEZ, path, interface, method, args, None,
                                  Gio.DBusCallFlags.NONE, 2500, None).unpack()

    def flag(self, path, interface, name, value):
        self.call(path, PROPERTIES, "Set", GLib.Variant(
            "(ssv)", (interface, name, GLib.Variant("b", value))))

    def ready(self):
        return gamepad_ready(self.address, Path("/proc/bus/input/devices").read_text())

    def finish_reset(self):
        if self.reset_path is not None:
            self.flag(self.reset_path, DEVICE, "Blocked", False)
            self.reset_path = None

    def attempt(self):
        try:
            if self.ready():
                self.status("connected")
                self.loop.quit()
                return False
            if self.bus is None or self.bus.is_closed():
                self.bus = Gio.bus_get_sync(Gio.BusType.SYSTEM)
            self.finish_reset()
            objects, = self.call("/", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects")
            adapters = {p: v[ADAPTER] for p, v in objects.items() if ADAPTER in v}
            if not adapters:
                self.status("unavailable")
                return self.later(10)
            # Some adapters only publish their remembered devices after power-on.
            found = next(((p, v[DEVICE]) for p, v in objects.items()
                          if DEVICE in v and v[DEVICE]["Address"].upper() == self.address), None)
            if not found:
                if len(adapters) == 1:
                    adapter, props = next(iter(adapters.items()))
                    if not props["Powered"]:
                        self.flag(adapter, ADAPTER, "Powered", True)
                        return self.later(1)
                self.status("unpaired")
                return self.later(10)
            path, props = found
            if not props["Paired"] or props["Blocked"]:
                self.status("unpaired" if not props["Paired"] else "unavailable")
                return self.later(10)
            if not adapters[props["Adapter"]]["Powered"]:
                self.flag(props["Adapter"], ADAPTER, "Powered", True)
                return self.later(1)
            if self.stale and time.monotonic() - self.last_reset >= 30:
                # Reset only this gamepad's stale HID channels, keeping its bond.
                self.last_reset = time.monotonic()
                self.flag(path, DEVICE, "Blocked", True)
                self.reset_path = path
                self.finish_reset()
                self.stale = False
            self.status("connecting")
            self.bus.call(BLUEZ, path, DEVICE, "Connect", None, None, Gio.DBusCallFlags.NONE,
                          10000, self.request, self.on_connect)
        except (GLib.Error, OSError, KeyError) as error:
            self.status("unavailable")
            print(error, file=sys.stderr)
            return self.later(8)
        return False

    def on_connect(self, bus, result):
        try:
            bus.call_finish(result)
            self.stale = True  # A successful link without an input node can still be stuck.
        except GLib.Error as error:
            message = str(error).lower()
            self.stale |= any(s in message for s in ("create-socket", "inprogress", "connection-busy"))
        # Give HID services time to create the kernel input node.
        GLib.timeout_add(900, self.verify)

    def verify(self):
        if self.ready():
            self.status("connected")
            self.loop.quit()
            return False
        self.failures += 1
        self.status("searching")
        return self.later(min(8, self.failures + 1))

    def stop(self, *_):
        self.request.cancel()
        if self.reset_path is not None:
            try:
                self.finish_reset()
            except GLib.Error as error:
                print(error, file=sys.stderr)
        self.loop.quit()
        return False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--address")
    parser.add_argument("--supervised", action="store_true", help="Stop when the launcher closes stdin")
    args = parser.parse_args()
    config = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config") / "consoleplus/controller-address"
    address = args.address or (config.read_text().strip() if config.is_file() else "")
    if not re.fullmatch(r"(?:[0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}", address):
        print("unpaired", flush=True)
        return 2
    worker = Reconnect(address.upper())
    if args.supervised:
        GLibUnix.fd_add_full(GLib.PRIORITY_HIGH, 0, GLib.IOCondition.HUP | GLib.IOCondition.ERR,
                              worker.stop)
    for sig in (signal.SIGTERM, signal.SIGINT):
        GLibUnix.signal_add(GLib.PRIORITY_HIGH, sig, worker.stop)
    GLib.idle_add(worker.attempt)
    worker.loop.run()
    return 0


if __name__ == "__main__":
    sys.exit(main())
