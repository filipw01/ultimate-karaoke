"""What the codes in a picture say: `decode-qr.py WIDTH HEIGHT`, the picture as one byte of grey for each pixel on the input.
One line for each code. It reads with the system's libquirc; without it: exit 3."""
import ctypes
import sys

try:
    quirc = ctypes.CDLL("libquirc.so.1")
except OSError:
    sys.exit(3)
if len(sys.argv) == 1:
    sys.exit(0)

quirc.quirc_new.restype = ctypes.c_void_p
quirc.quirc_begin.restype = ctypes.c_void_p
quirc.quirc_begin.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]
for name, more in (("resize", [ctypes.c_int, ctypes.c_int]), ("end", []), ("count", []), ("extract", [ctypes.c_int, ctypes.c_void_p])):
    getattr(quirc, f"quirc_{name}").argtypes = [ctypes.c_void_p, *more]
quirc.quirc_decode.argtypes = [ctypes.c_void_p, ctypes.c_void_p]

width, height = int(sys.argv[1]), int(sys.argv[2])
grey = sys.stdin.buffer.read()
assert len(grey) == width * height
reader = quirc.quirc_new()
assert quirc.quirc_resize(reader, width, height) == 0
ctypes.memmove(quirc.quirc_begin(reader, None, None), grey, len(grey))
quirc.quirc_end(reader)
# Larger than `struct quirc_code` and `struct quirc_data`; in the latter the text is after four numbers
code, data = ctypes.create_string_buffer(1 << 14), ctypes.create_string_buffer(1 << 16)
for index in range(quirc.quirc_count(reader)):
    quirc.quirc_extract(reader, index, code)
    if quirc.quirc_decode(code, data) == 0:
        print(ctypes.string_at(ctypes.addressof(data) + 16).decode())
