#!/usr/bin/env bash
# The Action's run of herald (ADR-0009). `check` reads the inputs and
# refuses what they cannot ask, saying why as the step's `refused` output;
# `run` reads them again and runs herald with them. The inputs arrive in the environment alone, and each line of ARGS is
# one argument, never read by a shell. A write step, taken with --apply, is
# refused in a job a pull_request or pull_request_target event starts, as
# such a job may run a pull request's code (ADR-0087).
set -euo pipefail

refuse() {
  local message="$1"
  echo "::error::$message"
  if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
    echo "refused=$message" >> "$GITHUB_OUTPUT"
  fi
  exit 1
}

boolean() {
  local input="$1" value="$2"
  if [[ "$value" != true && "$value" != false ]]; then
    refuse "herald's $input input is true or false"
  fi
}

trimmed() {
  local line="$1"
  line="${line#"${line%%[![:space:]]*}"}"
  printf '%s' "${line%"${line##*[![:space:]]}"}"
}

mode="${1:-}"
case "$mode" in
  check | run) ;;
  *) refuse "run.sh takes check or run" ;;
esac

COMMAND="${COMMAND:-}"
ARGS="${ARGS:-}"
TAG="${TAG:-}"
QUEUE="${QUEUE:-}"
APPLY="${APPLY:-false}"
PRIVATE="${PRIVATE:-false}"
ONLINE="${ONLINE:-false}"
boolean apply "$APPLY"
boolean private "$PRIVATE"
boolean online "$ONLINE"

arguments=()
writes=false
if [[ -n "$ARGS" ]]; then
  if [[ -n "$COMMAND" ]]; then
    refuse "herald's args input runs in place of its command input: give one of them"
  fi
  if [[ -n "$TAG$QUEUE" || "$APPLY" == true || "$PRIVATE" == true || "$ONLINE" == true ]]; then
    refuse "herald's args input takes no tag, queue, apply, private or online input: give each as an argument"
  fi
  while IFS= read -r line; do
    argument=$(trimmed "$line")
    if [[ -z "$argument" ]]; then
      continue
    fi
    arguments+=("$argument")
    if [[ "$argument" == --apply || "$argument" == --apply=* ]]; then
      writes=true
    fi
  done <<< "$ARGS"
  if [[ ${#arguments[@]} -eq 0 ]]; then
    refuse "herald's args input names no argument"
  fi
else
  command="${COMMAND:-announce}"
  case "$command" in
    announce) arguments=(announce --from github) ;;
    poll | housekeep | merge-queue | doctor) arguments=("$command") ;;
    *) refuse "herald's command input is announce, poll, housekeep, merge-queue or doctor" ;;
  esac
  if [[ -n "$TAG" && "$command" != announce ]]; then
    refuse "herald's tag input is announce's alone"
  fi
  if [[ (-n "$QUEUE" || "$APPLY" == true) && "$command" != merge-queue ]]; then
    refuse "herald's queue and apply inputs are merge-queue's alone"
  fi
  if [[ "$PRIVATE" == true && ("$command" == housekeep || "$command" == doctor) ]]; then
    refuse "herald's private input is announce's, poll's and merge-queue's alone"
  fi
  if [[ "$ONLINE" == true && "$command" != doctor ]]; then
    refuse "herald's online input is doctor's alone"
  fi
  if [[ -n "$TAG" ]]; then
    arguments+=("--release=$TAG")
  fi
  if [[ "$APPLY" == true ]]; then
    arguments+=(--apply)
    writes=true
  fi
  if [[ "$PRIVATE" == true ]]; then
    arguments+=(--private)
  fi
  if [[ "$ONLINE" == true ]]; then
    arguments+=(--online)
  fi
  if [[ -n "$QUEUE" ]]; then
    arguments+=(-- "$QUEUE")
  fi
fi

case "${GITHUB_EVENT_NAME:-}" in
  pull_request | pull_request_target)
    if [[ "$writes" == true ]]; then
      refuse "herald takes no write step (--apply) in a job a ${GITHUB_EVENT_NAME} event starts, which may run a pull request's code: run it on a schedule or in a job of the base repository's own (ADR-0087)"
    fi
    ;;
  *) ;;
esac

if [[ "$mode" == check ]]; then
  exit 0
fi

: "${HERALD:?HERALD is the binary to run}"
: "${CONFIG:?CONFIG is the config herald reads}"
global=("--config=$CONFIG")
if [[ -n "${LOG_LEVEL:-}" ]]; then
  global+=("--log-level=$LOG_LEVEL")
fi
if [[ -n "${LOG_FORMAT:-}" ]]; then
  global+=("--log-format=$LOG_FORMAT")
fi
exec "$HERALD" "${global[@]}" "${arguments[@]}"
