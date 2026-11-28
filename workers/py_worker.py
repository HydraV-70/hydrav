#!/usr/bin/env python3
"""Hydrav <-> Python worker. One JSON request per line, one reply per line."""
import sys, json, importlib

ALLOW = set(x for x in (sys.argv[1].split(",") if len(sys.argv) > 1 else []) if x)
_cache = {}

def load(name):
    if ALLOW and name not in ALLOW:
        raise PermissionError("package '%s' is not allowed" % name)
    if name not in _cache:
        _cache[name] = importlib.import_module(name)
    return _cache[name]

def resolve(root, path):
    obj = root
    for part in path.split("."):
        obj = getattr(obj, part)
    return obj

def plain(x):
    if x is None or isinstance(x, (bool, int, float, str)):
        return x
    if isinstance(x, (list, tuple)):
        return [plain(i) for i in x]
    if isinstance(x, dict):
        return {str(k): plain(v) for k, v in x.items()}
    if hasattr(x, "tolist"):
        return plain(x.tolist())
    if hasattr(x, "to_dict"):
        return plain(x.to_dict())
    if hasattr(x, "__dict__"):
        return plain(vars(x))
    return str(x)

def main():
    out = sys.stdout
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        rid = 0
        try:
            req = json.loads(line)
            rid = req["id"]
            fn = resolve(load(req["mod"]), req["fn"])
            args = list(req.get("args", []))
            kwargs = {}
            if args and isinstance(args[-1], dict) and "__kwargs__" in args[-1]:
                kwargs = args.pop()["__kwargs__"]
            value = plain(fn(*args, **kwargs))
            out.write(json.dumps({"id": rid, "ok": True, "value": value}) + "\n")
        except Exception as e:
            out.write(json.dumps({"id": rid, "ok": False,
                                  "error": "%s: %s" % (type(e).__name__, e)}) + "\n")
        out.flush()

if __name__ == "__main__":
    main()