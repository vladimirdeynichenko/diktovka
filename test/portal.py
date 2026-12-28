# Имитация портала GlobalShortcuts: принимает сочетания и через 2 секунды «нажимает» перевод, ещё через 6 — снова.
import dbus, dbus.service, sys
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus(); GS = 'org.freedesktop.portal.GlobalShortcuts'; ROOT = '/org/freedesktop/portal/desktop'
class Request(dbus.service.Object):
    @dbus.service.signal('org.freedesktop.portal.Request', signature='ua{sv}')
    def Response(self, code, res): pass
class Portal(dbus.service.Object):
    def reply(self, sender, token, res):
        path = f"{ROOT}/request/{sender[1:].replace('.', '_')}/{token}"
        r = Request(bus, path); GLib.timeout_add(50, lambda: r.Response(0, res))
        return dbus.ObjectPath(path)
    @dbus.service.method(GS, in_signature='a{sv}', out_signature='o', sender_keyword='s')
    def CreateSession(self, o, s=None):
        self.session = f"{ROOT}/session/{s[1:].replace('.', '_')}/{o['session_handle_token']}"
        return self.reply(s, o['handle_token'], dbus.Dictionary({'session_handle': self.session}, signature='sv'))
    @dbus.service.method(GS, in_signature='oa(sa{sv})sa{sv}', out_signature='o', sender_keyword='s')
    def BindShortcuts(self, session, keys, parent, o, s=None):
        for k, v in keys: print('портал:', k, '|', v['description'], '|', v['preferred_trigger'], flush=True)
        for t in (2000, 8000): GLib.timeout_add(t, lambda: self.Activated(dbus.ObjectPath(self.session), 'translate', dbus.UInt64(1), {}))
        done = dbus.Array([(k, dbus.Dictionary({'description': v['description'], 'trigger_description': 'x'}, signature='sv')) for k, v in keys], signature='(sa{sv})')
        return self.reply(s, o['handle_token'], dbus.Dictionary({'shortcuts': done}, signature='sv'))
    @dbus.service.signal(GS, signature='osta{sv}')
    def Activated(self, session, key, time, o): pass
    @dbus.service.method('org.freedesktop.DBus.Properties', in_signature='ss', out_signature='v')
    def Get(self, i, p): return dbus.UInt32(1)
    @dbus.service.method('org.freedesktop.host.portal.Registry', in_signature='sa{sv}')
    def Register(self, app, o): print('портал: программа', app, flush=True)
name = dbus.service.BusName('org.freedesktop.portal.Desktop', bus); Portal(bus, ROOT)
GLib.MainLoop().run()
