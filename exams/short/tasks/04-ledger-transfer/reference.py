import sys
from dataclasses import dataclass


class LedgerError(Exception):
    category = "LedgerError"
    code = "LedgerError"

class AccountError(LedgerError):
    category = "AccountError"

class DuplicateAccount(AccountError): code = "DuplicateAccount"
class AccountNotFound(AccountError): code = "AccountNotFound"
class AccountFrozen(AccountError): code = "AccountFrozen"

class TransactionError(LedgerError):
    category = "TransactionError"

class InvalidAmount(TransactionError): code = "InvalidAmount"
class LimitExceeded(TransactionError): code = "LimitExceeded"
class InsufficientFunds(TransactionError): code = "InsufficientFunds"


@dataclass
class Account:
    id: str
    balance: int
    limit: int
    frozen: bool = False


class Ledger:
    def __init__(self) -> None:
        self.accounts: dict[str, Account] = {}
        self.errors = {"AccountError": 0, "TransactionError": 0}

    def snapshot(self) -> dict[str, Account]:
        return {k: Account(a.id, a.balance, a.limit, a.frozen) for k, a in self.accounts.items()}

    def _get(self, aid: str) -> Account:
        acc = self.accounts.get(aid)
        if acc is None:
            raise AccountNotFound(f"account {aid} not found")
        return acc

    def execute_op(self, parts: list[str]) -> None:
        cmd = parts[0]
        if cmd == "OPEN":
            aid, bal, lim = parts[1], int(parts[2]), int(parts[3])
            if aid in self.accounts:
                raise DuplicateAccount(f"account {aid} already exists")
            if bal < 0:
                raise InvalidAmount("initial balance cannot be negative")
            if lim <= 0:
                raise InvalidAmount("limit must be positive")
            self.accounts[aid] = Account(aid, bal, lim)
        elif cmd in ("FREEZE", "UNFREEZE"):
            self._get(parts[1]).frozen = cmd == "FREEZE"
        elif cmd == "DEPOSIT":
            aid, amt = parts[1], int(parts[2])
            if amt <= 0:
                raise InvalidAmount("amount must be positive")
            acc = self._get(aid)
            if acc.frozen:
                raise AccountFrozen(f"account {aid} is frozen")
            acc.balance += amt
        elif cmd == "WITHDRAW":
            aid, amt = parts[1], int(parts[2])
            if amt <= 0:
                raise InvalidAmount("amount must be positive")
            acc = self._get(aid)
            if acc.frozen:
                raise AccountFrozen(f"account {aid} is frozen")
            if amt > acc.limit:
                raise LimitExceeded(f"amount {amt} exceeds limit {acc.limit} for {aid}")
            if amt > acc.balance:
                raise InsufficientFunds(f"account {aid} has {acc.balance}, needs {amt}")
            acc.balance -= amt
        elif cmd == "TRANSFER":
            src_id, dst_id, amt = parts[1], parts[2], int(parts[3])
            if amt <= 0:
                raise InvalidAmount("amount must be positive")
            if src_id == dst_id:
                raise InvalidAmount("cannot transfer to same account")
            src, dst = self._get(src_id), self._get(dst_id)
            if src.frozen:
                raise AccountFrozen(f"account {src_id} is frozen")
            if dst.frozen:
                raise AccountFrozen(f"account {dst_id} is frozen")
            if amt > src.limit:
                raise LimitExceeded(f"amount {amt} exceeds limit {src.limit} for {src_id}")
            if amt > src.balance:
                raise InsufficientFunds(f"account {src_id} has {src.balance}, needs {amt}")
            src.balance -= amt
            dst.balance += amt

    def report_lines(self) -> list[str]:
        out = [
            f"ACCOUNT {a.id}: balance={a.balance} limit={a.limit} "
            f"status={'frozen' if a.frozen else 'active'}"
            for _, a in sorted(self.accounts.items())
        ]
        out.append(
            f"ERRORS AccountError={self.errors['AccountError']} "
            f"TransactionError={self.errors['TransactionError']}"
        )
        return out


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    ledger = Ledger()
    lines = [s for raw in sys.stdin.read().splitlines() if (s := raw.strip()) and not s.startswith("#")]
    i = 0
    while i < len(lines):
        parts = lines[i].split()
        cmd = parts[0]
        if cmd == "BEGIN":
            batch_id, saved = parts[1], ledger.snapshot()
            i += 1
            step, failed = 0, False
            while i < len(lines) and lines[i].split()[0] != "COMMIT":
                if not failed:
                    step += 1
                    try:
                        ledger.execute_op(lines[i].split())
                    except LedgerError as err:
                        ledger.accounts = saved
                        ledger.errors[err.category] += 1
                        print(f"ROLLBACK {batch_id} step {step} [{err.category}/{err.code}]: {err}")
                        failed = True
                i += 1
            if not failed:
                print(f"COMMIT {batch_id}: {step} ops")
            i += 1
            continue
        if cmd == "REPORT":
            for line in ledger.report_lines():
                print(line)
        else:
            try:
                if cmd == "BALANCE":
                    acc = ledger._get(parts[1])
                    print(f"BALANCE {acc.id}: {acc.balance} ({'frozen' if acc.frozen else 'active'})")
                else:
                    ledger.execute_op(parts)
            except LedgerError as err:
                ledger.errors[err.category] += 1
                print(f"ERROR [{err.category}/{err.code}]: {err}")
        i += 1


if __name__ == "__main__":
    main()
