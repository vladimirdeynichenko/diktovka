"""Держать Option с клавишей в macOS: hold.py код-клавиши секунды."""
import ctypes, sys, time
cg = ctypes.CDLL("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices")
cg.CGEventCreateKeyboardEvent.restype = ctypes.c_void_p
cg.CGEventCreateKeyboardEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint16, ctypes.c_bool]
cg.CGEventSetFlags.argtypes = [ctypes.c_void_p, ctypes.c_uint64]
cg.CGEventPost.argtypes = [ctypes.c_uint32, ctypes.c_void_p]


def key(code, down, flags):
    e = cg.CGEventCreateKeyboardEvent(None, code, down)
    cg.CGEventSetFlags(e, flags)
    cg.CGEventPost(0, e)
    time.sleep(0.05)


OPTION, FN = 1 << 19, 1 << 23
key(58, True, OPTION)
key(int(sys.argv[1]), True, OPTION | FN)
time.sleep(float(sys.argv[2]))
key(int(sys.argv[1]), False, OPTION | FN)
key(58, False, 0)
