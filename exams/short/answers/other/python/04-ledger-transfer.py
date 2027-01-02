import sys
from collections import ChainMap, Counter
from collections.abc import Iterator, MutableMapping
from dataclasses import dataclass, replace
from typing import ClassVar


class LedgerError(Exception):
    category: ClassVar[str]

    def describe(self) -> str:
        return f"[{self.category}/{type(self).__name__}]: {self}"


class AccountError(LedgerError):
    category = "AccountError"


class DuplicateAccount(AccountError):
    pass


class AccountNotFound(AccountError):
    pass


class AccountFrozen(AccountError):
    pass


class TransactionError(LedgerError):
    category = "TransactionError"


class InvalidAmount(TransactionError):
    pass


class LimitExceeded(TransactionError):
    pass


class InsufficientFunds(TransactionError):
    pass


@dataclass(frozen=True, slots=True)
class Account:
    name: str
    balance: int
    limit: int
    frozen: bool = False

    @property
    def status(self) -> str:
        return "frozen" if self.frozen else "active"

    def check_active(self) -> None:
        if self.frozen:
            raise AccountFrozen(f"account {self.name} is frozen")

    def withdraw(self, amount: int) -> "Account":
        if amount > self.limit:
            raise LimitExceeded(f"amount {amount} exceeds limit {self.limit} for {self.name}")
        if amount > self.balance:
            raise InsufficientFunds(f"account {self.name} has {self.balance}, needs {amount}")
        return replace(self, balance=self.balance - amount)


type Accounts = MutableMapping[str, Account]


def lookup(accounts: Accounts, name: str) -> Account:
    if name not in accounts:
        raise AccountNotFound(f"account {name} not found")
    return accounts[name]


def execute(accounts: Accounts, words: list[str]) -> None:
    command, name, *args = words
    if command == "OPEN":
        if name in accounts:
            raise DuplicateAccount(f"account {name} already exists")
        balance, limit = map(int, args)
        if balance < 0:
            raise InvalidAmount("initial balance cannot be negative")
        if limit <= 0:
            raise InvalidAmount("limit must be positive")
        accounts[name] = Account(name, balance, limit)
        return
    if command in ("FREEZE", "UNFREEZE", "BALANCE"):
        account = lookup(accounts, name)
        if command == "BALANCE":
            print(f"BALANCE {name}: {account.balance} ({account.status})")
        else:
            accounts[name] = replace(account, frozen=command == "FREEZE")
        return

    amount = int(args[-1])
    if amount <= 0:
        raise InvalidAmount("amount must be positive")
    if command == "TRANSFER" and name == args[0]:
        raise InvalidAmount("cannot transfer to same account")
    source = lookup(accounts, name)
    target = lookup(accounts, args[0]) if command == "TRANSFER" else None
    source.check_active()
    if target is not None:
        target.check_active()
    if command == "DEPOSIT":
        accounts[name] = replace(source, balance=source.balance + amount)
    else:
        accounts[name] = source.withdraw(amount)
        if target is not None:
            accounts[target.name] = replace(target, balance=target.balance + amount)


def batch(
    name: str, commands: Iterator[list[str]], accounts: Accounts, errors: Counter[str]
) -> None:
    changes: dict[str, Account] = {}
    staged = ChainMap(changes, accounts)
    count = 0
    for words in commands:
        if words[0] == "COMMIT":
            accounts.update(changes)
            print(f"COMMIT {name}: {count} ops")
            return
        count += 1
        try:
            execute(staged, words)
        except LedgerError as error:
            errors[error.category] += 1
            print(f"ROLLBACK {name} step {count} {error.describe()}")
            for skipped in commands:
                if skipped[0] == "COMMIT":
                    break
            return


def report(accounts: Accounts, errors: Counter[str]) -> None:
    for name in sorted(accounts):
        account = accounts[name]
        print(
            f"ACCOUNT {name}: balance={account.balance} limit={account.limit} "
            f"status={account.status}"
        )
    print(
        f"ERRORS AccountError={errors[AccountError.category]} "
        f"TransactionError={errors[TransactionError.category]}"
    )


def read_commands() -> Iterator[list[str]]:
    for line in sys.stdin:
        words = line.split()
        if words and not words[0].startswith("#"):
            yield words


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    accounts: dict[str, Account] = {}
    errors: Counter[str] = Counter()
    commands = read_commands()
    for words in commands:
        if words[0] == "BEGIN":
            batch(words[1], commands, accounts, errors)
        elif words[0] == "REPORT":
            report(accounts, errors)
        else:
            try:
                execute(accounts, words)
            except LedgerError as error:
                errors[error.category] += 1
                print(f"ERROR {error.describe()}")


if __name__ == "__main__":
    main()
