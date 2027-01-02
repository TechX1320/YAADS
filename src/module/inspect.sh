# Optional metrics. A missing node never results in a permission change.
z=/sys/block/zram0/mm_stat
if [ -r "$z" ]; then
    awk 'NR==1 && NF>=3 {printf "ZRAM0: %.0f MiB logical / %.0f MiB compressed / %.0f MiB allocated\n",$1/1048576,$2/1048576,$3/1048576}' "$z"
fi
for f in /sys/kernel/debug/wakeup_sources /d/wakeup_sources; do
    [ -r "$f" ] || continue
    awk 'NR==1 {for(i=1;i<=NF;i++) if ($i=="wakeup_count") col=i;next}
         col && $col+0>0 { print $col, $1 }' "$f" | sort -nr | head -n 5 | awk '{print "Wakeup count: " $1 "  " $2}'
    break
done
