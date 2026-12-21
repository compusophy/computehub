#!/usr/bin/env bash
# One colony run: a fresh medium (a bare git repository on the laptop), the maker's release of
# TASKS held-out tasks, the members started on both machines with POLICY until MINUTES pass, then
# the report. WHO: solo (Qwen4 alone, one stream), colony (two Qwen4 alters on this PC, the 9B on
# the laptop's CPU and the 4B on its GPU), smoke (one alter and the 4B, for a short check).
# usage: tools/colony/run.sh RUN POLICY MINUTES WHO [TASKS] [SEED]
set -u
RUN=$1; POLICY=$2; MIN=$3; WHO=$4; TASKS=${5:-60}; SEEDK=${6:-7}
REPO=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
BIN=$REPO/target/debug/colony.exe
SUITE=$REPO/evals/suites/iq.jsonl
DATA=${COLONY_DATA:-$REPO/../computehub-data/colony}/$RUN
KEY=${COLONY_KEY:-$HOME/.ssh/id_ed25519}
CO=${COLONY_CO:-}  # the laptop, user@host: smoke and colony need it
export GIT_SSH_COMMAND="ssh -i $KEY -o BatchMode=yes"
ssh_co() { ssh -i "$KEY" -o BatchMode=yes "$CO" "$@"; }
REMOTE="ssh://$CO/~/colony/runs/$RUN.git"
DOMAIN=colony.invalid  # a reserved name: no mail goes anywhere
MAIL="maker@$DOMAIN"
say() { echo "[$(date +%H:%M:%S)] $*"; }

[ -e "$DATA" ] && { say "$DATA exists: pick a new run name"; exit 2; }
mkdir -p "$DATA"
ssh_co "git init -q --bare -b main ~/colony/runs/$RUN.git && mkdir -p ~/colony/clones/$RUN" || exit 3
git clone -q "$REMOTE" "$DATA/maker" || exit 3
cd "$DATA/maker" || exit 3
printf '* -text\n' > .gitattributes
cat > README.md <<EOF
The medium of colony run $RUN: marks/ holds every mark (a task, a claim, an attempt, a note, a
goodbye), each a file named by its content's hash. Members only add files; git merges them by
union. Policy: $POLICY. See tools/colony in computehub.
EOF
GIT_AUTHOR_NAME=maker GIT_AUTHOR_EMAIL=$MAIL GIT_COMMITTER_NAME=maker \
  GIT_COMMITTER_EMAIL=$MAIL git add -A
GIT_AUTHOR_NAME=maker GIT_AUTHOR_EMAIL=$MAIL GIT_COMMITTER_NAME=maker \
  GIT_COMMITTER_EMAIL=$MAIL git commit -q -m "the medium for $RUN"
git push -q origin HEAD:main || exit 3
"$BIN" seed --medium "$DATA/maker" --suite "$SUITE" --tasks "$TASKS" --seed "$SEEDK" || exit 3
UNTIL=$(( $(date +%s%3N) + MIN * 60000 ))
echo "$UNTIL" > "$DATA/until"
say "released $TASKS tasks; members work until $(date -d @$((UNTIL / 1000)) +%H:%M:%S)"

pc() {  # pc NAME
  git clone -q "$REMOTE" "$DATA/$1"
  "$BIN" member --medium "$DATA/$1" --suite "$SUITE" --name "$1" --model qwen4-35b-a3b \
    --url http://127.0.0.1:8091/v1/chat/completions --policy "$POLICY" --until "$UNTIL" \
    --seed "$SEEDK" > "$DATA/$1.log" 2>&1 &
}
co() {  # co NAME MODEL PORT
  # Only the member goes to the background, all its streams away from ssh, so ssh returns.
  ssh_co "cd ~/colony/clones/$RUN && git clone -q ~/colony/runs/$RUN.git $1 && { setsid nohup ~/colony/bin/colony member --medium ~/colony/clones/$RUN/$1 --suite ~/colony/iq.jsonl --name $1 --model $2 --url http://127.0.0.1:$3/v1/chat/completions --policy $POLICY --until $UNTIL --ms 1500000 --seed $SEEDK > ~/colony/logs/$RUN-$1.log 2>&1 < /dev/null & }"
  say "started $1 on the laptop"
}
case $WHO in
  solo) pc qwen4-a ;;
  smoke) pc qwen4-a; co co-4b qwen3.5-4b 8090 ;;
  colony) pc qwen4-a; pc qwen4-b; co co-9b qwen3.5-9b 8080; co co-4b qwen3.5-4b 8090 ;;
  *) say "WHO is solo, smoke or colony"; exit 2 ;;
esac

# A game stops the run at once: this PC's members end (their goodbyes unsaid) and the run is
# marked so.
while [ "$(date +%s%3N)" -lt $((UNTIL + 90000)) ]; do
  if tasklist 2>/dev/null | grep -i -q -E "overwatch|diablo|wow\.exe|wowclassic|league of legends|valorant|fortnite|runelite|osclient|starcraft|hearthstone|heroesofthestorm|call of duty|cod\.exe|steam_game|eldenring|cyberpunk|baldur|helldivers|marvel"; then
    say "a game is running: stopping this PC's members"
    taskkill //F //IM colony.exe > /dev/null 2>&1
    touch "$DATA/STOPPED-FOR-GAME"
    break
  fi
  sleep 15
done
wait
ssh_co "sleep 5; pgrep -af 'colony/bin/colony member' | grep -c $RUN" 2>/dev/null
"$BIN" report --medium "$DATA/maker" --until "$UNTIL" > "$DATA/report.md" 2> "$DATA/report.err"
for n in co-9b co-4b; do
  scp -q -i "$KEY" -o BatchMode=yes "$CO:colony/logs/$RUN-$n.log" "$DATA/$n.log" 2>/dev/null
done
say "done: $DATA/report.md"
cat "$DATA/report.md"
