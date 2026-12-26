# End-to-end check of Switch

Starts two Switch engines, drives them through their JSON, and prints a pass/fail table: link up, text, a picture, files
of 1 KB and 50 MB and a folder both ways with equal SHA-256, "copy and paste off", and a link that comes back after
either side is killed. "Copy" goes through the shared clipboard, "Send" through Send files. Needs Node 22.2 or later,
nothing else. Exit code 0 means nothing failed; read the skipped lines too, they were not tested.

```bash
node scripts/e2e/e2e.mjs --engine <path to iswitch-engine>                   # both on this computer, 127.0.0.1
node scripts/e2e/e2e.mjs --engine scripts/e2e/fake-engine.mjs                # checks the kit itself (Mac, Linux)
```

Two computers: copy `e2e.mjs` and the engine to the other one, and let the kit start its side there. The other computer
must let the port in (Windows: a Private network and a firewall rule for that engine).

```bash
node scripts/e2e/e2e.mjs --engine <engine here> \
  --b "ssh <other> node <folder>/e2e.mjs side <folder>/iswitch-engine 48102" --b-addr <its address>:48102
```

## What it leaves alone

It never uses the real clipboard, mouse or keyboard, the installed Switch, its port or its settings, and there is no
option to. Each side works in a temp folder that is deleted at the end. It starts an engine only if that engine's usage
line names `--test`; any other one gets a FAIL and is not started. So a real paste in Finder or Explorer, the pointer,
and files over 200 MB (they wait for the pointer) are still checked by hand.

## What the engine must offer

`iswitch-engine --json --test <dir> --port <port>`, named in the usage line it prints when started without `--json`:

- settings, received files (`<dir>/drop`) and everything else inside `<dir>`; the mouse and keyboard are not watched, and
  input from others moves nothing; not announced on the network;
- the usual events and commands, and `"board": true` in `ready` if it has a clipboard of its own for tests. Without it
  the Copy checks are skipped. With it:
  - command `{"test_copy": {"text": "..."} | {"png": "<path>"} | {"files": ["<path>", ...]}}`: as if the user copied that;
  - event `{"type": "test_board", "text": "..." | "png": "<path>" | "files": ["<path>", ...]}`: a copy from another
    device is now on this clipboard.
