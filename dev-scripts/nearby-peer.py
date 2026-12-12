#!/usr/bin/env python3
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
"""A stand-in for a second device in Mega Jump's "Use as remote" and "Use as
display", speaking touchHLE's nearby play protocol (dev-docs/multiplayer.md)
on the local network. It prints every packet the game sends and can send the
game's own packets.

Usage:
  nearby-peer.py remote [--steer]   advertise as a remote control and accept the
                                    display's connection; --steer then presses
                                    Play, plays the first stage, taps and tilts
                                    left and right
  nearby-peer.py display [--menu]   look for a remote and connect to it; --menu
                                    then tells it to show its main menu
"""

import socket
import struct
import sys
import threading
import time

PORT = 47621
PROTOCOL = "touchHLE-GK 1"
SESSION = "com.getsetgames.megajump.remote"
PEER_ID = "1424242424"
NAME = "Mac test peer"

NAMES = {
    1: "DirX", 2: "ShowMainMenu", 3: "ShowStageSelect", 4: "ShowGame",
    5: "ShowGamePlaying", 6: "ShowGameOver", 7: "ShowPause", 8: "ShowWaiting",
    9: "MainMenuPlay", 10: "StageLeft", 11: "StageRight", 12: "WorldLeft",
    13: "WorldRight", 14: "PlayStage", 15: "SaveStar", 16: "Pause",
    17: "GameOverRestart", 18: "GameOverStages", 19: "PauseResume",
    20: "MusicDisable", 21: "SoundDisable", 22: "MusicEnable", 23: "SoundEnable",
    24: "GameStart", 25: "SaveStarCount", 26: "StageSelectShow",
    27: "StageSelectMoveLeft", 28: "StageSelectMoveRight",
    29: "WorldSelectMoveLeft", 30: "WorldSelectMoveRight", 31: "PlayerID",
    32: "PlayerState", 33: "PlayerTap",
}


def log(*text):
    print(time.strftime("%H:%M:%S"), *text, flush=True)


class Connection:
    def __init__(self, sock):
        self.sock = sock
        self.counter = 0
        self.lock = threading.Lock()

    def send_packet(self, packet_id, payload=b""):
        with self.lock:
            data = struct.pack("<II", self.counter, packet_id) + payload
            self.counter += 1
            self.sock.sendall(struct.pack(">I", len(data)) + data)
        log("sent", NAMES.get(packet_id, packet_id), payload.hex())

    def receive_packets(self):
        buffer = b""
        counts = {}
        while True:
            chunk = self.sock.recv(4096)
            if not chunk:
                log("the other side closed the connection")
                return
            buffer += chunk
            while len(buffer) >= 4:
                (length,) = struct.unpack(">I", buffer[:4])
                if len(buffer) < 4 + length:
                    break
                frame, buffer = buffer[4:4 + length], buffer[4 + length:]
                counter, packet_id = struct.unpack("<II", frame[:8])
                name = NAMES.get(packet_id, str(packet_id))
                counts[name] = counts.get(name, 0) + 1
                if name in ("PlayerState", "DirX") and counts[name] % 30 != 1:
                    continue
                log(f"received #{counter} {name} ({counts[name]}) {frame[8:].hex()}")


def read_line(sock):
    line = b""
    while not line.endswith(b"\n"):
        chunk = sock.recv(1)
        if not chunk:
            raise ConnectionError("closed")
        line += chunk
    return line.decode().rstrip("\n")


def remote(steer):
    listener = socket.socket()
    listener.bind(("0.0.0.0", 0))
    listener.listen(1)
    tcp_port = listener.getsockname()[1]
    udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    udp.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    udp.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
    udp.bind(("0.0.0.0", PORT))
    announce = f"{PROTOCOL}\tANNOUNCE\t{SESSION}\t{PEER_ID}\t0\t{tcp_port}\t{NAME}".encode()

    answered = set()

    def advertise():
        next_announcement = 0.0
        while True:
            now = time.time()
            if now >= next_announcement:
                udp.sendto(announce, ("255.255.255.255", PORT))
                next_announcement = now + 1.0
            udp.settimeout(max(0.05, next_announcement - time.time()))
            try:
                message, sender = udp.recvfrom(2048)
            except socket.timeout:
                continue
            if message.decode(errors="replace").startswith(f"{PROTOCOL}\tPROBE\t{SESSION}"):
                udp.sendto(announce, sender)
                if sender not in answered:
                    answered.add(sender)
                    log("answering probes from", sender)

    threading.Thread(target=advertise, daemon=True).start()
    log(f"advertising as a remote; accepting connections on port {tcp_port}")
    sock, address = listener.accept()
    hello = read_line(sock).split("\t")
    log("connection from", address, "peer", hello[3], "named", hello[4])
    sock.sendall(f"{PROTOCOL}\tACCEPT\n".encode())
    connection = Connection(sock)
    if steer:
        def steer_game():
            time.sleep(3)
            connection.send_packet(9)
            time.sleep(3)
            connection.send_packet(14)
            time.sleep(5)
            connection.send_packet(33)
            time.sleep(1)
            for step in range(600):
                tilt = 0.6 if (step // 50) % 2 == 0 else -0.6
                connection.send_packet(1, struct.pack("<f", tilt))
                time.sleep(1 / 30)
        threading.Thread(target=steer_game, daemon=True).start()
    connection.receive_packets()


def display(menu):
    udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    udp.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    udp.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
    udp.bind(("0.0.0.0", PORT))
    log("looking for a remote")
    next_probe = 0.0
    while True:
        now = time.time()
        if now >= next_probe:
            udp.sendto(f"{PROTOCOL}\tPROBE\t{SESSION}".encode(), ("255.255.255.255", PORT))
            next_probe = now + 1.0
        udp.settimeout(max(0.05, next_probe - time.time()))
        try:
            message, sender = udp.recvfrom(2048)
        except socket.timeout:
            continue
        fields = message.decode(errors="replace").split("\t")
        if len(fields) == 7 and fields[1] == "ANNOUNCE" and fields[2] == SESSION and fields[3] != PEER_ID:
            break
    log("found", fields[6], "peer", fields[3], "at", sender[0], "port", fields[5])
    sock = socket.create_connection((sender[0], int(fields[5])), timeout=10)
    sock.settimeout(None)
    sock.sendall(f"{PROTOCOL}\tHELLO\t{SESSION}\t{PEER_ID}\t{NAME}\n".encode())
    answer = read_line(sock)
    log("answer:", answer.split("\t")[-1])
    connection = Connection(sock)
    if menu:
        connection.send_packet(2)
    connection.receive_packets()


if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] not in ("remote", "display"):
        print(__doc__)
        sys.exit(64)
    if sys.argv[1] == "remote":
        remote("--steer" in sys.argv)
    else:
        display("--menu" in sys.argv)
