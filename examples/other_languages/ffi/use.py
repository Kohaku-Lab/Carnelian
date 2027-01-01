"""Call the C library with Python's standard library."""

import ctypes as c
import sys
from pathlib import Path


class Reply(c.Structure):
    """The fields of ShopReply in shop.h."""

    _fields_ = [("status", c.c_int32), ("data", c.c_void_p), ("len", c.c_size_t)]


def load(path: Path) -> c.CDLL:
    """Load the library and describe its two functions to ctypes."""
    lib = c.CDLL(str(path.resolve()))
    lib.shop_receipt.argtypes = [c.c_char_p, c.c_size_t]
    lib.shop_receipt.restype = Reply
    lib.shop_free.argtypes = [Reply]
    lib.shop_free.restype = None
    return lib


def receipt(lib: c.CDLL, text: str) -> str:
    """Read a receipt or raise an exception with the library's message."""
    data = text.encode("utf-8")
    reply = lib.shop_receipt(data, len(data))
    try:
        message = c.string_at(reply.data, reply.len).decode("utf-8")
        if reply.status == 1:
            raise ValueError(message)
        if reply.status != 0:
            raise RuntimeError(message)
        return message
    finally:
        lib.shop_free(reply)


if __name__ == "__main__":
    shop = load(Path(sys.argv[1]))
    print(receipt(shop, "Tea 2 150\nCafé 1 95"))
    try:
        receipt(shop, "Tea 2 150\nBad")
    except ValueError as error:
        print(error)
