# The image of the CI job `checks` (.gitlab-ci.yml): Python 3.12 with Node, which the JS checks need and the python image has not,
# put in once, when the image is built, instead of downloaded by every job (issue #532). Built on the runner's machine from this file
# alone, with no context, under the tag scripts/check_ci_image.py holds to the file, the first 12 hex digits of its sha256:
#   docker build --tag localhost/caravan-ci/checks:<tag> - < ci/checks.Dockerfile
# Any change to this file, a comment too, is a new tag, built before the pipeline of its merge request runs.
#
# The base is pinned by its digest, the one the runner's machine already holds: a tag on Docker Hub moves. A new base: pull its tag
# on that machine and pin the digest `docker image inspect --format '{{index .RepoDigests 0}}' <image>` says.
FROM python:3.12@sha256:42dc0ee40d7707e2f2ee506a1cbe52e09ab11c207c5b429342638f83177601fe

# Node, pinned with its checksum from https://nodejs.org/dist/v24.21.0/SHASUMS256.txt. A download that stalls is dropped and tried
# again: on 2026-10-21 one stood for the whole 30 minutes of a CI job on a connection that had stopped. Below 10 KB/s for 30 s, or
# over 5 minutes, an attempt is given up; four more follow.
ENV NODE_VERSION=24.21.0
RUN curl -fsSL --connect-timeout 20 --speed-limit 10000 --speed-time 30 --max-time 300 --retry 4 --retry-all-errors --retry-delay 5 \
      "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.gz" -o /tmp/node.tgz \
 && echo "6e1db87ef58b8819e5d5402eff1536491b18edd8eb7bee5ef7897876e88dc5ff  /tmp/node.tgz" | sha256sum -c - \
 && tar -xzf /tmp/node.tgz -C /usr/local --strip-components=1 \
 && rm /tmp/node.tgz
