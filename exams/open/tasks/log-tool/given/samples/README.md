# Sample Expected Outputs

These files show the exact expected output of `logpulse` on `given/samples/logs`:

- `summary.txt`: `logpulse summary given/samples/logs`
- `summary.json`: `logpulse summary --format json given/samples/logs`
- `errors.txt`: `logpulse errors given/samples/logs`
- `errors.json`: `logpulse errors --format json given/samples/logs`
- `timeline.txt`: `logpulse timeline --bucket hour given/samples/logs`
- `timeline.json`: `logpulse timeline --bucket hour --format json given/samples/logs`
- `search.txt`: `logpulse search --pattern "timeout|signature" given/samples/logs`
- `search.json`: `logpulse search --pattern "timeout|signature" --format json given/samples/logs`
