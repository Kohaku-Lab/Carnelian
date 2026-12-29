"""Uses `python.crn`, built as the extension module `shop`."""

from concurrent.futures import ThreadPoolExecutor

from shop import Item, SoldOut, add_tag, count_primes, price_in, total

tea = Item("tea", price_in("$4.50"), count=3)
cake = Item("cake", 3)
print(Item.__doc__)
print(tea.label())
print(total([tea, cake]), total([tea, cake], discount=0.5))

# Methods and functions change what they are given.
tea.sell(2)
print(tea)
tags = ["hot"]
add_tag(tags, "new")
print(tags)

# Errors are exceptions.
try:
    tea.sell(5)
except SoldOut as error:
    print(f"only {error.left} of {error.name} left")
try:
    price_in("cheap")
except ValueError as error:
    print(error)

# A list comes out of an object as a copy, so a new one is put in.
try:
    tea.tags.append("hot")
except TypeError as error:
    print(error)
tea.tags = [*tea.tags, "hot"]
print(tea.tags)

# These run at the same time, each on a processor of its own.
with ThreadPoolExecutor() as threads:
    print(list(threads.map(count_primes, [100, 1000, 10_000])))
