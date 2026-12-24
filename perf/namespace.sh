# The armoury-perf-* namespace lifecycle that `perf:scale-anchor` and `perf:reeval` source (Stories 2.13, 4.8).
# The task sets task, root, fixtures, record, namespace, kube, control_plane and work, and defines append_fail_row.
# shellcheck shell=bash disable=SC2154 # the task sets these variables
created=""
interrupted=""
current=""
result=""
streams=()

revision() {
  local head
  head="$(cat "$root/.git/HEAD" 2>/dev/null || true)"
  if [[ "$head" =~ ^[0-9a-f]{40}$ ]]; then echo "${head:0:12}"; else echo unknown; fi
}

# Runs the task's measure.mjs `$1` export over the remaining JSON arguments and prints its answer.
measure() {
  node --input-type=module -e '
const [file, name, ...args] = process.argv.slice(1);
const measure = await import(file);
const answer = measure[name](...args.map((arg) => JSON.parse(arg)));
console.log(typeof answer === "string" ? answer : JSON.stringify(answer));
' "$fixtures/measure.mjs" "$@"
}

# Follows `kubectl logs -f` into a file (or stdout), again after each end: a restarted container ends the stream.
stream() {
  local into="$1"
  shift
  while :; do
    kubectl logs -f "$@" >>"$into" 2>/dev/null || true
    sleep 5
  done
}

stop_streams() {
  local pid children
  for pid in ${streams[@]+"${streams[@]}"}; do
    children="$(pgrep -P "$pid" 2>/dev/null || true)"
    kill "$pid" 2>/dev/null || true
    # shellcheck disable=SC2086 # one pid per word
    [ -z "$children" ] || kill $children 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  done
  streams=()
}

# Adds the control plane's restarts and OOM kills since the last reading to $work/health.json.
poll_health() {
  local pods state
  pods="$(kubectl get pods "${kube[@]}" "${control_plane[@]}" -o jsonpath='{range .items[*]}{.metadata.name}{" "}{.status.containerStatuses[0].restartCount}{" "}{.status.containerStatuses[0].lastState.terminated.reason}{"\n"}{end}' 2>/dev/null)" || return 0
  state="$(cat "$work/health.json" 2>/dev/null || echo null)"
  measure trackHealth "$state" "$(node -e 'console.log(JSON.stringify(process.argv[1].split("\n")))' "$pods")" >"$work/health.next" &&
    mv "$work/health.next" "$work/health.json" || true
}

create_namespace() {
  echo "$task: creating namespace $namespace"
  # Set first: an interrupt during the create must still delete the namespace.
  created=1
  OKTETO_CONTEXT="$ARMOURY_OKTETO_CONTEXT" okteto namespace create "$namespace" --use=false
  kubectl create deployment perf-keepalive "${kube[@]}" --replicas=0 \
    --image=public.ecr.aws/docker/library/node:26.13.1-bookworm-slim@sha256:5df79989ed685e09f0a98019db4cebfb22fb9df1a53c0161664a011f7ff6b0f1
  keep_awake &
  streams+=($!)
}

# NOTE: Okteto's garbage collector scales a namespace to zero after 3 h without a Deployment change (it deleted a
# 3 h 12 min old driver Pod); a run lasts longer, so an empty Deployment changes every 40 minutes.
keep_awake() {
  while :; do
    kubectl patch deployment/perf-keepalive "${kube[@]}" \
      -p "{\"spec\":{\"template\":{\"metadata\":{\"annotations\":{\"at\":\"$(date +%s)\"}}}}}" >/dev/null 2>&1 || true
    sleep 2400
  done
}

# Deletes only the namespace this run created, also on failure and interrupt; an interrupt adds no row.
cleanup() {
  local status=$?
  trap - EXIT
  # A second Ctrl-C must not kill `okteto namespace delete` and leave the namespace behind.
  trap '' INT TERM
  stop_streams
  if [ -n "$interrupted" ] || [ "$status" -eq 130 ]; then
    status="${interrupted:-130}"
  elif [ -z "$result" ]; then
    result="fail at ${current:-start}"
    status=1
    append_fail_row || echo "$task: could not append the row to $record" >&2
  fi
  if [ -n "$created" ]; then
    echo "$task: deleting namespace $namespace"
    OKTETO_CONTEXT="$ARMOURY_OKTETO_CONTEXT" okteto namespace delete "$namespace" ||
      echo "$task: could not delete namespace $namespace; delete it by hand" >&2
  fi
  rm -rf "$work"
  exit "$status"
}

trap_cleanup() {
  trap cleanup EXIT
  trap 'interrupted=130; exit 130' INT
  trap 'interrupted=143; exit 143' TERM
}

# Ends the run by its row's result: a miss is a blocking finding (Story 2.13 D6, Story 4.8).
finish() {
  case "$result" in
  pass | smoke) exit 0 ;;
  smoke*)
    echo "$task: smoke MISS: below the scale anchor, so not a gate result; look at the missed gates before the full run." >&2
    exit 1
    ;;
  *)
    echo "$task: MISS: a ${task#perf:} gate was missed." >&2
    echo "$task: this is a blocking finding: raise it in Portfolio (add_item) with severity high and the R11 line above." >&2
    exit 1
    ;;
  esac
}
