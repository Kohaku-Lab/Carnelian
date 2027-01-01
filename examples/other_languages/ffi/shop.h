/* UTF-8 receipt API. Copy the reply before releasing it with shop_free. */
#ifndef SHOP_H
#define SHOP_H
#include <stdint.h>
#include <stddef.h>

/* Status: 0 receipt, 1 invalid input, 2 internal error. No trailing NUL. */
typedef struct { int32_t status; uint8_t *data; size_t len; } ShopReply;

/* Supply len readable, immutable bytes in one allocation at a non-null address. */
ShopReply shop_receipt(const uint8_t *data, size_t len);
/* Release each reply exactly once; do not modify its pointer or length.
   A reply with a null data pointer is ignored. */
void shop_free(ShopReply reply);
#endif
