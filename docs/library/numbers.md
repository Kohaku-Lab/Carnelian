# Numbers

## `std.math`

`hypot(3, 4)` gives `5.0`.

| Name | What it does |
|---|---|
| `PI`, `E`, `TAU`, `inf`, `nan` | constants |
| `floor(value)`, `ceil(value)`, `trunc(value)` | round down, up or towards zero to an `int` |
| `trunc_div(a, b)` | integer division towards zero: `trunc_div(-7, 3)` is `-2`, while `-7 // 3` is `-3` |
| `round_to(value, digits)` | `round(value, digits)` of Python |
| `isclose(left, right, rel_tol=1e-9, abs_tol=0.0)` | compare within a tolerance |
| `isnan(value)`, `isinf(value)`, `isfinite(value)` | test a float |
| `sqrt(value)`, `cbrt(value)`, `pow(value, exponent)`, `hypot(across, up)` | roots, powers and distance |
| `exp(value)`, `exp2(value)`, `log(value)`, `log2(value)`, `log10(value)`, `log_base(value, base)` | exponents and logarithms |
| `sin(angle)`, `cos(angle)`, `tan(angle)` | angles in radians |
| `asin(value)`, `acos(value)`, `atan(value)`, `atan2(up, across)` | angles in radians as results |
| `sinh(value)`, `cosh(value)`, `tanh(value)` | hyperbolic functions |
| `degrees(angle)`, `radians(angle)` | an angle in the other unit |
| `clamp(value, low, high)`, `copysign(magnitude, sign)` | a value within two bounds or with another sign |
| `gcd(left, right)`, `lcm(left, right)`, `factorial(value)` | whole numbers |

Where Python raises `ValueError` or `OverflowError`, the program stops. What is not a number, and comes in, comes out again.

## `std.decimal`

`price = Decimal("2.50")` keeps both decimal places. Invalid text stops the program.
For input from outside, use `price = parse_decimal(text) or raise`.
`price.round_to(2)` rounds to cents. `price.round_to(2, rounding=ROUND_UP)` rounds away from zero.

| Name | What it does |
|---|---|
| `Decimal(value=0)` | an exact decimal from an `int` or `str` |
| `parse_decimal(text)` | an exact decimal from ASCII digits, with an optional sign, point and exponent |
| `DecimalError` | a bad decimal, with `column` counting from one and `message` |
| `int(x)`, `float(x)` | the whole part or the nearest float; also `x.as_int()` and `x.as_float()` |
| `abs(x)`, `x.sqrt()` | magnitude (also `x.abs()`) and square root; `bool(x)` tests for a nonzero amount |
| `round_to(digits, rounding=ROUND_HALF_EVEN)` | rounds to this many places behind the point; negative for tens and above |
| `quantize(other, rounding=ROUND_HALF_EVEN)` | rounds to the last place of `other` |
| `ROUND_HALF_EVEN`, `ROUND_HALF_UP`, `ROUND_HALF_DOWN` | nearest; ties to even, away from zero or toward zero |
| `ROUND_UP`, `ROUND_DOWN`, `ROUND_FLOOR`, `ROUND_CEILING` | away from zero, toward zero, down or up |
| `ROUND_05UP` | away from zero when truncation leaves a 0 or 5, otherwise toward zero |

`+`, `-`, `*` and `/` take two decimals. Arithmetic rounds to 28 significant digits, with ties going to even.
`str` keeps trailing zeros: `1.10` plus `2.20` gives `3.30`. Comparison and dict keys ignore those zeros.
Only finite values are supported. Places run from `1E+999999` down to `1E-1000026`. `parse_decimal` raises
`DecimalError` for text outside that range. Arithmetic rounds at the smallest place and keeps zero within range.
A zero divisor, overflow, or a `quantize` that would need more than 28 digits stops the program.

## `std.statistics`

`percentile([10.0, 20.0], 95)` gives `19.5`.

| Name | What it does |
|---|---|
| `mean(data)`, `median(data)` | the arithmetic mean and the middle value, both floats |
| `median_low(data)`, `median_high(data)` | the lower and upper middle values |
| `mode(data)`, `multimode(data)` | the first most frequent value, or all of them in order of first appearance |
| `variance(data)`, `stdev(data)` | sample variance and standard deviation, from at least two values |
| `pvariance(data)`, `pstdev(data)` | the same for a whole population, from at least one value |
| `percentile(data, percent)` | linear interpolation from the minimum (0) to the maximum (100); `percent` is an integer |
| `quantiles(data, n=4, method="exclusive")` | the `n - 1` cuts; `"inclusive"` counts the extremes as the ends of the population |
| `correlation(x, y)` | Pearson's correlation coefficient |
| `linear_regression(x, y, proportional=False)` | `(slope, intercept)` of the least squares line; `proportional=True` sets the intercept to zero |

Give a list of finite floats. The two middle values and the modes also work with other ordered types, such as text.
The mean, variance and standard deviation round only the result, so `mean([1e16, 1.0, -1e16])` gives `1.0 / 3.0`.
Only `multimode` accepts an empty list. For the last two functions give at least two pairs.

## `std.bench`

`measure(100, work)` calls `work()` once to warm up and times the next 100 calls.

| Name | What it does |
|---|---|
| `Stats` | stores `runs`, `min_ms`, `median_ms`, `mean_ms`, `p95_ms`, `max_ms` and `stdev_ms` |
| `summarize(samples)` | the `Stats` of times in milliseconds |
| `measure(runs, work, warmup=1)` | makes `warmup` untimed calls, times `runs` calls with `std.time.Instant` and returns `Stats` |
| `speedup(baseline_ms, candidate_ms)` | how many times faster the candidate is |

Give back what the function works out, or Rust may leave the work out. For a file write, return the byte count.
Use `warmup=0` to skip the warmup. Measure an optimized build.

`print(stats)` shows them in one line. `p95_ms` is `percentile(samples, 95)` from
[`std.statistics`](#stdstatistics). `stdev_ms` is the sample standard deviation, or `0.0` for one sample.

## `std.random`

| Name | What it does |
|---|---|
| `randint(low, high)` | an integer from `low` to `high`, both included |
| `random()` | a float from 0.0 up to and without 1.0 |
| `uniform(low, high)` | a float between both |
| `choice(items)`, `sample(items, count)` | one of the items, or `count` of them, none twice |
| `shuffle(items)` | puts a list in random order |
| `randbytes(count)` | that many bytes |
| `Rng(seed)` | the same as methods, with the same values for the same seed: `rng = Rng(42)`, then `rng.randint(1, 6)` |

The functions give other values each time. Where a test or a game has to come out the same again, make an `Rng` and hand
it on. Its values are the same on every system, and are not those of `random.Random(42)` in Python. A function that uses
one changes it, and says so: `def roll(mutable rng: Rng) -> int:`.

**None of this is a secret.** Passwords and tokens belong in `std.secrets`.

## `std.secrets`

`token = token_urlsafe() or raise` makes a token for a URL. `nbytes` counts input bytes, not output characters.

| Name | What it does |
|---|---|
| `token_bytes(nbytes=32)` | `nbytes` cryptographically strong random bytes from the operating system, or `IoError` |
| `token_hex(nbytes=32)` | lowercase hexadecimal token (`2 * nbytes` characters), or `IoError` |
| `token_urlsafe(nbytes=32)` | URL-safe Base64 token without `=` padding, or `IoError` |
| `randbelow(exclusive_upper_bound)` | unbiased random integer in `[0, exclusive_upper_bound)`, or `IoError` |
| `choice(items)` | randomly chosen element from a non-empty list, or `IoError` |
| `compare_digest(left, right)` | constant-time comparison of two byte sequences |

All randomness comes from the operating system's cryptographic random source. A negative count, a non-positive bound,
or an empty list stops the program.

---

[The standard library: all pages](README.md)
