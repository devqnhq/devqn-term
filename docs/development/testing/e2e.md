# End-to-end tests

Read this before a release or when you add a feature. The tests start the real app on Linux, click through every feature
and look at the result on the server. What each file covers is in [e2e/README.md](../../../e2e/README.md).

With Docker, on any system. Nothing else is installed on your computer:

```sh
e2e/docker.sh            # everything
e2e/docker.sh files ftp  # some of the files in e2e/tests
e2e/docker.sh unit       # the unit tests, on Linux
```

On Windows run it in Git Bash. The log and a picture of the window for each failure go to `dist/e2e-out`. The first run
compiles everything. To free the space:

```sh
docker volume rm devqn-term-build devqn-term-cargo && docker image rm devqn-term-e2e
```

On a Linux computer made for testing, `e2e/servers.sh` and `e2e/run.sh` work without Docker. `servers.sh` adds a user with
a known password, so never run it on your own computer.

Traps:

- `cargo test` replaces the program that these tests start. Build again afterwards.
- Do not compile anything else meanwhile. On a busy computer, features fail that are fine.
