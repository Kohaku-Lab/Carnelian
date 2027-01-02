"""A build owns its project lock until publication, even when the caller exits early."""

import errno
import json
import os
import sys

from carnelian._rs import specialization


def main():
    text = json.load(sys.stdin.buffer)
    artifact = specialization(text, sys.executable)
    # Write the reply directly, without leaving anything for interpreter shutdown to flush.
    reply = json.dumps(artifact).encode("ascii")
    try:
        while reply:
            reply = reply[os.write(sys.stdout.fileno(), reply) :]
    except OSError as error:
        # Direct invocation with a disconnected pipe reports EINVAL on Windows.
        if error.errno != errno.EPIPE and not (os.name == "nt" and error.errno == errno.EINVAL):
            raise


if __name__ == "__main__":
    main()
