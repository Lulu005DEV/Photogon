"""Takes doubled targets out of a list of library functions (.tbd).

Zig's list names several kinds of arm64e; written as arm64 they are the same
target several times over, which linkers refuse.
"""
import re
import sys


def once(match):
    names = []
    for name in match.group(1).replace("\n", " ").split(","):
        name = name.strip()
        if name and name not in names:
            names.append(name)
    return "targets: [ " + ", ".join(names) + " ]"


sys.stdout.write(re.sub(r"targets:\s*\[([^\]]*)\]", once, sys.stdin.read()))
