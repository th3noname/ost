# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
"""The device fixtures' desktop portal (tools/coverage/fixtures.sh): the
Camera portal (org.freedesktop.portal.Camera, version 1) on the fixtures'
private session bus, as xdg-desktop-portal answers it for a sandboxed app
that may use the camera.

- IsCameraPresent: true (the fixtures' PipeWire camera).
- AccessCamera: grants at once. The Request object goes at the path the
  caller computes from its bus name and handle_token, and its Response
  (0, the access given) follows shortly after the reply.
- OpenPipeWireRemote: a new connection to the fixtures' PipeWire server
  ($XDG_RUNTIME_DIR/pipewire-0), handed over as a file descriptor.

- org.freedesktop.host.portal.Registry.Register(app_id, options): a host
  (unsandboxed) app naming itself, as ashpd::register_host_app does. As in
  xdg-desktop-portal, a bus connection is associated with an app once: a
  second Register, or a Register after a Camera call, fails ("Connection
  already associated with an application ID"). The ID must be OST's
  (APP_ID); another fails the call.
- The GlobalShortcuts portal (org.freedesktop.portal.GlobalShortcuts,
  version 1), as a desktop answers it once the person has said yes:
  CreateSession makes a session at the path the caller computes from its
  bus name and session_handle_token; BindShortcuts binds every shortcut
  asked for, each with its preferred trigger as the trigger description
  (or the one the control interface set for it, as when the person picked
  another key); ListShortcuts gives the session's bound shortcuts.
- The control interface (CONTROL), for tests: SetBindAnswer(response,
  triggers) sets the answer to the next binds (0 bound, 1 cancelled by the
  person, 2 refused, as a Request's Response) and the triggers the person
  picked ({id: trigger}); Activate(id) sends Activated, then Deactivated,
  for that shortcut to every session that bound it and returns how many it
  went to; Sessions() lists the sessions with what they bound.
- With OST_MOCK_PORTAL_REQUIRE_REGISTRATION=1 in its environment, the
  Camera and GlobalShortcuts calls are refused (org.freedesktop.portal.Error.NotAllowed) on a
  connection that hasn't registered OST's ID, so a missing registration
  fails the test.

Run by fixtures.sh with the fixtures' environment; stops with its bus.
"""

import os
import socket

import dbus
import dbus.mainloop.glib
import dbus.service
from gi.repository import GLib

NAME = "org.freedesktop.portal.Desktop"
PATH = "/org/freedesktop/portal/desktop"
CAMERA = "org.freedesktop.portal.Camera"
REQUEST = "org.freedesktop.portal.Request"
REGISTRY = "org.freedesktop.host.portal.Registry"
SHORTCUTS = "org.freedesktop.portal.GlobalShortcuts"
SESSION = "org.freedesktop.portal.Session"
CONTROL = "io.github.RandyNorthrup.ost.MockPortal"
# OST's app ID (src/calling/global_shortcuts.rs APP_ID, its .desktop file).
APP_ID = "io.github.RandyNorthrup.ost"
REQUIRE_REGISTRATION = os.environ.get("OST_MOCK_PORTAL_REQUIRE_REGISTRATION") == "1"


def refused(name, message):
    return dbus.exceptions.DBusException(message, name=name)


class Request(dbus.service.Object):
    @dbus.service.signal(REQUEST, signature="ua{sv}")
    def Response(self, response, results):  # noqa: N802 (D-Bus names)
        pass

    @dbus.service.method(REQUEST)
    def Close(self):  # noqa: N802
        self.remove_from_connection()


def bus_path(sender, kind, token):
    return f"{PATH}/{kind}/{sender[1:].replace('.', '_')}/{token}"


class Session(dbus.service.Object):
    def __init__(self, bus, path, sessions):
        super().__init__(bus, path)
        self.path = path
        self.sessions = sessions
        # {id: (description, trigger description)}, as bound.
        self.bound = {}

    @dbus.service.signal(SESSION, signature="a{sv}")
    def Closed(self, details):  # noqa: N802
        pass

    @dbus.service.method(SESSION)
    def Close(self):  # noqa: N802
        self.sessions.pop(self.path, None)
        self.remove_from_connection()


class Portal(dbus.service.Object):
    def __init__(self, bus):
        super().__init__(bus, PATH)
        self.bus = bus
        self.requests = []
        # The app ID each bus connection is associated with: the one it
        # registered, or "" when a Camera call came first.
        self.apps = {}
        # GlobalShortcuts: the sessions by path; the next binds' answer.
        self.sessions = {}
        self.bind_response = 0
        self.picked = {}

    def respond(self, sender, options, response, results):
        """A Request at the caller's path for options' handle_token,
        answered with (response, results) shortly after the reply."""
        path = bus_path(sender, "request", str(options.get("handle_token", "ost")))
        request = Request(self.bus, path)
        self.requests.append(request)

        def answer():
            request.Response(dbus.UInt32(response), dbus.Dictionary(results, signature="sv"))
            return False

        GLib.timeout_add(50, answer)
        return dbus.ObjectPath(path)

    def session_of(self, sender, handle):
        session = self.sessions.get(str(handle))
        if session is None or not str(handle).startswith(bus_path(sender, "session", "")):
            raise refused("org.freedesktop.portal.Error.NotFound", f"no session {handle} of {sender}")
        return session

    @staticmethod
    def shortcut_list(bound):
        return dbus.Array(
            [
                dbus.Struct(
                    (
                        dbus.String(i),
                        dbus.Dictionary(
                            {"description": dbus.String(d), "trigger_description": dbus.String(t)}, signature="sv"
                        ),
                    )
                )
                for i, (d, t) in bound.items()
            ],
            signature="(sa{sv})",
        )

    def portal_call(self, sender):
        app = self.apps.setdefault(sender, "")
        if REQUIRE_REGISTRATION and app != APP_ID:
            raise refused(
                "org.freedesktop.portal.Error.NotAllowed",
                f"{sender} made a portal call without registering {APP_ID} (org.freedesktop.host.portal.Registry)",
            )

    @dbus.service.method(REGISTRY, in_signature="sa{sv}", out_signature="", sender_keyword="sender")
    def Register(self, app_id, options, sender=None):  # noqa: N802
        if sender in self.apps:
            raise refused("org.freedesktop.portal.Error.Failed", "Connection already associated with an application ID")
        if str(app_id) != APP_ID:
            raise refused("org.freedesktop.portal.Error.InvalidArgument", f"app ID {app_id!r}, not {APP_ID!r}")
        self.apps[sender] = APP_ID

    @dbus.service.method(CAMERA, in_signature="a{sv}", out_signature="o", sender_keyword="sender")
    def AccessCamera(self, options, sender=None):  # noqa: N802
        self.portal_call(sender)
        token = str(options.get("handle_token", "ost"))
        path = f"{PATH}/request/{sender[1:].replace('.', '_')}/{token}"
        request = Request(self.bus, path)
        self.requests.append(request)

        def respond():
            request.Response(dbus.UInt32(0), dbus.Dictionary({}, signature="sv"))
            return False

        GLib.timeout_add(50, respond)
        return dbus.ObjectPath(path)

    @dbus.service.method(CAMERA, in_signature="a{sv}", out_signature="h", sender_keyword="sender")
    def OpenPipeWireRemote(self, options, sender=None):  # noqa: N802
        self.portal_call(sender)
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], "pipewire-0"))
        fd = dbus.types.UnixFd(s.fileno())
        s.close()
        return fd

    @dbus.service.method(SHORTCUTS, in_signature="a{sv}", out_signature="o", sender_keyword="sender")
    def CreateSession(self, options, sender=None):  # noqa: N802
        self.portal_call(sender)
        path = bus_path(sender, "session", str(options.get("session_handle_token", "ost")))
        self.sessions[path] = Session(self.bus, path, self.sessions)
        return self.respond(sender, options, 0, {"session_handle": dbus.String(path)})

    @dbus.service.method(SHORTCUTS, in_signature="oa(sa{sv})sa{sv}", out_signature="o", sender_keyword="sender")
    def BindShortcuts(self, session_handle, shortcuts, parent_window, options, sender=None):  # noqa: N802
        self.portal_call(sender)
        session = self.session_of(sender, session_handle)
        if self.bind_response != 0:
            return self.respond(sender, options, self.bind_response, {})
        for i, props in shortcuts:
            trigger = self.picked.get(str(i), str(props.get("preferred_trigger", "")))
            session.bound[str(i)] = (str(props.get("description", "")), trigger)
        return self.respond(sender, options, 0, {"shortcuts": self.shortcut_list(session.bound)})

    @dbus.service.method(SHORTCUTS, in_signature="oa{sv}", out_signature="o", sender_keyword="sender")
    def ListShortcuts(self, session_handle, options, sender=None):  # noqa: N802
        self.portal_call(sender)
        session = self.session_of(sender, session_handle)
        return self.respond(sender, options, 0, {"shortcuts": self.shortcut_list(session.bound)})

    @dbus.service.signal(SHORTCUTS, signature="osta{sv}")
    def Activated(self, session_handle, shortcut_id, timestamp, options):  # noqa: N802
        pass

    @dbus.service.signal(SHORTCUTS, signature="osta{sv}")
    def Deactivated(self, session_handle, shortcut_id, timestamp, options):  # noqa: N802
        pass

    @dbus.service.method(CONTROL, in_signature="ua{ss}", out_signature="")
    def SetBindAnswer(self, response, triggers):  # noqa: N802
        self.bind_response = int(response)
        self.picked = {str(k): str(v) for k, v in triggers.items()}

    @dbus.service.method(CONTROL, in_signature="s", out_signature="u")
    def Activate(self, shortcut_id):  # noqa: N802
        sent = 0
        now = dbus.UInt64(int(GLib.get_monotonic_time() / 1000))
        for path, session in list(self.sessions.items()):
            if str(shortcut_id) in session.bound:
                none = dbus.Dictionary({}, signature="sv")
                self.Activated(dbus.ObjectPath(path), shortcut_id, now, none)
                self.Deactivated(dbus.ObjectPath(path), shortcut_id, now, none)
                sent += 1
        return dbus.UInt32(sent)

    @dbus.service.method(CONTROL, in_signature="", out_signature="a(sas)")
    def Sessions(self):  # noqa: N802
        return dbus.Array(
            [dbus.Struct((p, dbus.Array(sorted(s.bound), signature="s"))) for p, s in self.sessions.items()],
            signature="(sas)",
        )

    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="ss", out_signature="v")
    def Get(self, interface, prop):  # noqa: N802
        return self.GetAll(interface)[prop]

    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):  # noqa: N802
        if interface == CAMERA:
            return {"IsCameraPresent": dbus.Boolean(True), "version": dbus.UInt32(1)}
        if interface == REGISTRY:
            return {"version": dbus.UInt32(1)}
        if interface == SHORTCUTS:
            return {"version": dbus.UInt32(1)}
        raise refused("org.freedesktop.DBus.Error.UnknownInterface", f"no interface {interface}")


def main():
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    name = dbus.service.BusName(NAME, bus)  # noqa: F841 (held while it runs)
    Portal(bus)
    GLib.MainLoop().run()


if __name__ == "__main__":
    main()
