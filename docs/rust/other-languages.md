# Call Carnelian from Node.js, a browser or C

```js
const { receipt } = require('./shop.node');
console.log(receipt('Tea 2 150\nCafé 1 95'));
```

Each row gives a name, a quantity and a price in cents. The examples below print that receipt, then try a second order
with a bad row. All three print:

```text
Tea x2: 300
Café x1: 95
Total: 395 cents
Invalid order on line 2
```

You write a small Rust wrapper around one Carnelian library. There is no `export … to javascript`.
The wrappers pass the error message, not the `BadOrder` class or its fields.

| Caller | What to build | Extra Rust in this example |
|---|---|---|
| Node.js | [Native addon](#native-nodejs-addon) for each platform and architecture | 4 lines and a 3-line build script |
| Browser or Node.js | [WebAssembly](#webassembly) with a JavaScript loader for each | 5 lines for both |
| A language that calls C | [Shared library](#c-interface) for each platform and architecture | A C interface with explicit memory management |

The counts exclude comments, blank lines and the shared library project. You need [Rust and Cargo](../start/install.md).
Choose the caller you need. The projects build independently. Use `python3` if that is the name of your Python command.
The macOS commands have not been tested on a Mac.

## The shared library project

From the root of a checkout, run:

```sh
cd examples/other_languages
```

Stay in this directory for all the commands. The [files](../../examples/other_languages/) are already there.
To start outside the repository instead, run `carnelian new shop --lib` in an empty folder. Keep its `Cargo.toml`,
`build.rs` and `src/lib.rs`, replace `shop/src/shop.crn` below and create the folder for your wrapper **beside** `shop`.
The checkout uses local paths to Carnelian; `new` uses Git.

`shop/src/shop.crn`:

```python
"""Make a receipt from lines of product, quantity and unit price in cents."""


class BadOrder(Exception):
    """An invalid row in the order."""

    line: int

    def __str__(self) -> str:
        return f"Invalid order on line {self.line}"


def receipt(text: str) -> str raise BadOrder:
    """Check the whole order before returning the receipt."""
    lines = items(text.splitlines()) or raise
    return "\n".join(lines)


def items(rows: view list[str]) -> own list[str] raise BadOrder:
    """Calculate line totals and the grand total for up to 1000 items."""
    lines: list[str] = []
    total = 0
    for number, row in enumerate(rows, 1):
        if not row.strip():
            continue
        fields = row.split()
        if len(fields) != 3 or len(lines) == 1000:
            raise BadOrder(number)
        name, count, price = fields
        units = int(count) or raise BadOrder(number)
        cents = int(price) or raise BadOrder(number)
        if not (1 <= units <= 10000 and 0 <= cents <= 1000000):
            raise BadOrder(number)

        amount = units * cents
        total += amount
        lines.append(f"{name} x{units}: {amount}")

    lines.append(f"Total: {total} cents")
    return lines
```

Rust sees `receipt(text: &str) -> Result<String, BadOrder>`. The wrapper calls only `receipt`.
`items` borrows its input and returns a `Vec<String>`; no lists cross the language boundary.

<details>
<summary>The three other files in the checkout's shop project</summary>

`shop/Cargo.toml`:

```toml
[package]
name = "shop"
version = "0.1.0"
edition = "2021"

[workspace]

[dependencies]
carnelian-std = { path = "../../../src/carnelian-std" }

[build-dependencies]
carnelian = { path = "../../.." }
```

`shop/build.rs`:

```rust
//! Compile the Carnelian library.

fn main() {
    carnelian::build("src");
}
```

`shop/src/lib.rs`:

```rust
//! Order totals shared by all three libraries.

include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));
pub use self::shop::*;
```

</details>

## Native Node.js addon

[napi-rs](https://napi.rs/) turns the Rust function into a Node addon. The `Err` becomes a JavaScript `Error`.

`native/Cargo.toml`:

```toml
[package]
name = "shop-node"
version = "0.1.0"
edition = "2021"

[workspace]

[lib]
crate-type = ["cdylib"]

[dependencies]
shop = { path = "../shop" }
napi = "3"
napi-derive = "3"

[build-dependencies]
napi-build = "2"
```

`native/build.rs`:

```rust
//! Prepare the Node addon for the host platform.

fn main() {
    napi_build::setup();
}
```

`native/src/lib.rs`:

```rust
//! Native Node.js entry point.

/// Return a receipt or throw a JavaScript Error.
#[napi_derive::napi]
pub fn receipt(text: String) -> napi::Result<String> {
    shop::receipt(&text).map_err(|error| napi::Error::from_reason(error.to_string()))
}
```

`use.cjs` takes the path to either Node module as its first argument:

```js
// Print a receipt and catch an invalid order, with either Node binding.
const { receipt } = require(process.argv[2]);
console.log(receipt('Tea 2 150\nCafé 1 95'));
try {
    receipt('Tea 2 150\nBad');
} catch (error) {
    if (!(error instanceof Error)) throw error;
    console.log(error.message);
}
```

```sh
cargo build --manifest-path native/Cargo.toml --release --target-dir target
```

Copy the library with the `.node` extension. On Linux:

```sh
cp target/release/libshop_node.so shop.node
```

On macOS:

```sh
cp target/release/libshop_node.dylib shop.node
```

On Windows (PowerShell):

```powershell
Copy-Item target/release/shop_node.dll shop.node
```

Now run the example with [Node.js](https://nodejs.org/):

```sh
node use.cjs ./shop.node
```

## WebAssembly

`carnelian wasm` builds a program with a `main`. To **call a function**, build a Rust library instead and let
[wasm-bindgen](https://wasm-bindgen.github.io/wasm-bindgen/) write the JavaScript that passes strings in and out.
The order comes in as text, so the module needs no access to files.

`wasm/Cargo.toml`:

```toml
[package]
name = "shop-web"
version = "0.1.0"
edition = "2021"

[workspace]

[lib]
crate-type = ["cdylib"]

[dependencies]
shop = { path = "../shop" }
wasm-bindgen = "=0.2.129"
```

`wasm/src/lib.rs`:

```rust
//! Browser and Node.js WebAssembly entry point.

use wasm_bindgen::prelude::*;

/// Return a receipt or throw a JavaScript Error.
#[wasm_bindgen]
pub fn receipt(text: &str) -> Result<String, JsError> {
    shop::receipt(text).map_err(|error| JsError::new(&error.to_string()))
}
```

The command-line tool and the crate must have the same version. With Rust installed through rustup, set up once:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
```

Build once, then choose the loader. Keep each generated `shop.js` beside its own `shop_bg.wasm`.

```sh
cargo build --manifest-path wasm/Cargo.toml --release --target wasm32-unknown-unknown --target-dir target
```

### Node.js

Use the same `use.cjs` as for the native addon:

```sh
wasm-bindgen --target nodejs --out-dir wasm/node --out-name shop target/wasm32-unknown-unknown/release/shop_web.wasm
node use.cjs ./wasm/node/shop.js
```

### Browser

`wasm/index.html` loads the module over HTTP. Wait for `init()` before calling `receipt`:

```html
<!doctype html>
<meta charset="utf-8">
<title>Shop receipt</title>
<pre id="receipt"></pre>
<script type="module">
    import init, { receipt } from './web/shop.js';
    await init();
    const output = document.querySelector('#receipt');
    output.textContent = receipt('Tea 2 150\nCafé 1 95');
    try {
        receipt('Tea 2 150\nBad');
    } catch (error) {
        output.textContent += '\n' + error.message;
    }
</script>
```

```sh
wasm-bindgen --target web --out-dir wasm/web --out-name shop target/wasm32-unknown-unknown/release/shop_web.wasm
python -m http.server 8000 --bind 127.0.0.1 --directory wasm
```

Open `http://127.0.0.1:8000/`. The browser shows the same four lines as Node. Stop the server with Ctrl+C.

## C interface

Use a shared library from any language that can call these C functions and receive a struct by value.
The [complete Rust wrapper](../../examples/other_languages/ffi/src/lib.rs) and
[C header](../../examples/other_languages/ffi/shop.h) define two calls:

- `shop_receipt(data, len)` borrows the caller's UTF-8 bytes for this call. Rust allocates the reply.
  Read exactly `len` bytes from the reply's `data`, not up to a zero byte. Status `0` means a receipt,
  `1` an input error and `2` a caught panic.
- `shop_free(reply)` releases the bytes. Pass the unchanged reply exactly once, after reading it, even for an error.
  Do not call C's `free` on it.

`ffi/Cargo.toml`:

```toml
[package]
name = "shop-c"
version = "0.1.0"
edition = "2021"

[workspace]

[lib]
crate-type = ["cdylib"]

[dependencies]
shop = { path = "../shop" }
```

The [ctypes caller](../../examples/other_languages/ffi/use.py) uses only the Python standard library. Build for the
machine that runs it:

```sh
cargo build --manifest-path ffi/Cargo.toml --release --target-dir target
```

On Linux:

```sh
python ffi/use.py target/release/libshop_c.so
```

On macOS:

```sh
python ffi/use.py target/release/libshop_c.dylib
```

On Windows:

```powershell
python ffi/use.py target/release/shop_c.dll
```
