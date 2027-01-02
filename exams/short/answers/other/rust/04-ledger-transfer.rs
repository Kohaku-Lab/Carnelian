use std::collections::BTreeMap;
use std::{fmt, io};

#[derive(Clone, Copy)]
struct Account {
    balance: i64,
    limit: i64,
    frozen: bool,
}

impl Account {
    fn status(&self) -> &'static str {
        if self.frozen { "frozen" } else { "active" }
    }

    fn check_active(&self, id: &str) -> Result<(), LedgerError> {
        if self.frozen {
            return Err(LedgerError::AccountFrozen(id.into()));
        }
        Ok(())
    }

    fn debit(&mut self, id: &str, amount: i64) -> Result<(), LedgerError> {
        if amount > self.limit {
            return Err(LedgerError::LimitExceeded(id.into(), amount, self.limit));
        }
        if amount > self.balance {
            return Err(LedgerError::InsufficientFunds(id.into(), self.balance, amount));
        }
        self.balance -= amount;
        Ok(())
    }
}

enum LedgerError {
    DuplicateAccount(String),
    AccountNotFound(String),
    AccountFrozen(String),
    InvalidAmount(&'static str),
    LimitExceeded(String, i64, i64),
    InsufficientFunds(String, i64, i64),
}

impl LedgerError {
    fn is_account_error(&self) -> bool {
        matches!(self, Self::DuplicateAccount(_) | Self::AccountNotFound(_) | Self::AccountFrozen(_))
    }
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let category = if self.is_account_error() { "AccountError" } else { "TransactionError" };
        write!(f, "[{category}/")?;
        match self {
            Self::DuplicateAccount(id) => write!(f, "DuplicateAccount]: account {id} already exists"),
            Self::AccountNotFound(id) => write!(f, "AccountNotFound]: account {id} not found"),
            Self::AccountFrozen(id) => write!(f, "AccountFrozen]: account {id} is frozen"),
            Self::InvalidAmount(message) => write!(f, "InvalidAmount]: {message}"),
            Self::LimitExceeded(id, amount, limit) => {
                write!(f, "LimitExceeded]: amount {amount} exceeds limit {limit} for {id}")
            }
            Self::InsufficientFunds(id, balance, amount) => {
                write!(f, "InsufficientFunds]: account {id} has {balance}, needs {amount}")
            }
        }
    }
}

struct Batch<'a> {
    name: &'a str,
    steps: usize,
    originals: BTreeMap<&'a str, Option<Account>>,
}

#[derive(Default)]
struct Ledger<'a> {
    accounts: BTreeMap<&'a str, Account>,
    batch: Option<Batch<'a>>,
    account_errors: usize,
    transaction_errors: usize,
}

impl<'a> Ledger<'a> {
    fn get(&self, id: &str) -> Result<Account, LedgerError> {
        self.accounts.get(id).copied().ok_or_else(|| LedgerError::AccountNotFound(id.into()))
    }

    fn save(&mut self, id: &'a str, account: Account) {
        let old = self.accounts.insert(id, account);
        if let Some(batch) = &mut self.batch {
            batch.originals.entry(id).or_insert(old);
        }
    }

    fn execute(&mut self, args: &[&'a str]) -> Result<(), LedgerError> {
        use LedgerError::*;
        if args[0] == "REPORT" {
            for (id, acc) in &self.accounts {
                println!("ACCOUNT {id}: balance={} limit={} status={}", acc.balance, acc.limit, acc.status());
            }
            println!("ERRORS AccountError={} TransactionError={}", self.account_errors, self.transaction_errors);
            return Ok(());
        }
        let id = args[1];
        match args[0] {
            "OPEN" => {
                if self.accounts.contains_key(id) {
                    return Err(DuplicateAccount(id.into()));
                }
                let balance = args[2].parse().unwrap();
                let limit = args[3].parse().unwrap();
                if balance < 0 {
                    return Err(InvalidAmount("initial balance cannot be negative"));
                }
                if limit <= 0 {
                    return Err(InvalidAmount("limit must be positive"));
                }
                self.save(id, Account { balance, limit, frozen: false });
            }
            "FREEZE" | "UNFREEZE" => {
                let mut acc = self.get(id)?;
                acc.frozen = args[0] == "FREEZE";
                self.save(id, acc);
            }
            "BALANCE" => {
                let acc = self.get(id)?;
                println!("BALANCE {id}: {} ({})", acc.balance, acc.status());
            }
            "DEPOSIT" | "WITHDRAW" | "TRANSFER" => {
                let amount: i64 = args.last().unwrap().parse().unwrap();
                if amount <= 0 {
                    return Err(InvalidAmount("amount must be positive"));
                }
                let transfer = args[0] == "TRANSFER";
                if transfer && id == args[2] {
                    return Err(InvalidAmount("cannot transfer to same account"));
                }
                let mut src = self.get(id)?;
                let dst = if transfer { Some(self.get(args[2])?) } else { None };
                src.check_active(id)?;
                if let Some(mut dest) = dst {
                    dest.check_active(args[2])?;
                    src.debit(id, amount)?;
                    dest.balance += amount;
                    self.save(args[2], dest);
                } else if args[0] == "DEPOSIT" {
                    src.balance += amount;
                } else {
                    src.debit(id, amount)?;
                }
                self.save(id, src);
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    fn fail(&mut self, error: LedgerError) {
        if error.is_account_error() {
            self.account_errors += 1;
        } else {
            self.transaction_errors += 1;
        }
        if let Some(batch) = self.batch.take() {
            for (id, original) in batch.originals {
                if let Some(account) = original {
                    self.accounts.insert(id, account);
                } else {
                    self.accounts.remove(id);
                }
            }
            println!("ROLLBACK {} step {} {error}", batch.name, batch.steps);
        } else {
            println!("ERROR {error}");
        }
    }
}

fn main() -> io::Result<()> {
    let input = io::read_to_string(io::stdin())?;
    let mut ledger = Ledger::default();
    let mut skipping = false;
    for line in input.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if skipping {
            skipping = line != "COMMIT";
            continue;
        }
        let args: Vec<_> = line.split_whitespace().collect();
        match args[0] {
            "BEGIN" => {
                ledger.batch = Some(Batch { name: args[1], steps: 0, originals: BTreeMap::new() });
            }
            "COMMIT" => {
                let batch = ledger.batch.take().unwrap();
                println!("COMMIT {}: {} ops", batch.name, batch.steps);
            }
            _ => {
                if let Some(batch) = &mut ledger.batch {
                    batch.steps += 1;
                }
                if let Err(error) = ledger.execute(&args) {
                    skipping = ledger.batch.is_some();
                    ledger.fail(error);
                }
            }
        }
    }
    Ok(())
}
