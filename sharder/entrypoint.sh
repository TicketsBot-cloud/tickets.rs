#!/bin/bash
SHARDER_ID=$(uname -n | cut -s -d- -f2)
export SHARDER_ID
exec /srv/sharder/sharder
