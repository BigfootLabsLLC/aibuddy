#!/bin/bash
(sleep 1 && open http://localhost:3141) &
AIBUDDY_DB=~/.config/aibuddy/aibuddy.db exec /Users/danbaker/Projects/AITaskTracker/target/debug/aibuddy serve --port 3141
