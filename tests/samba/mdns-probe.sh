#!/bin/bash
# ถาม mDNS จาก "เครื่องอื่น" (network namespace) ว่ามี _smb._tcp ไหม · ผล: mdns=found|none
set -u
cleanup() { ip netns del mpeer 2>/dev/null; ip link del mhost 2>/dev/null; }
cleanup
trap cleanup EXIT
ip netns add mpeer
ip link add mhost type veth peer name mpeer0
ip link set mpeer0 netns mpeer
ip addr add 192.168.78.1/24 dev mhost
ip link set mhost up
ip -n mpeer addr add 192.168.78.2/24 dev mpeer0
ip -n mpeer link set mpeer0 up
sleep 2
resolvectl mdns mhost yes
sleep 6
reply=$(ip netns exec mpeer bash -c '
    exec 3<>/dev/udp/192.168.78.1/5353
    printf "\x00\x00\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x04_smb\x04_tcp\x05local\x00\x00\x0c\x00\x01" >&3
    timeout 5 dd bs=4096 count=1 <&3 2>/dev/null | tr -c "[:alnum:]_" " "')
case $reply in *raksa*) echo mdns=found ;; *) echo mdns=none ;; esac
