from pathlib import Path
import math,struct,binascii,random
root=Path(__file__).resolve().parents[1] / "samples"
root.mkdir(exist_ok=True)
out=bytearray()
rnd=random.Random(723)
for i in range(512):
    seq=i+(i>=81)+(i>=350)-(i>=121)
    sensor=round(256*(25+4*math.sin(i/13)+0.9*math.sin(i/4)+2*math.cos(i/26)))
    body=struct.pack(">IHHBBI",0xD3A57C96,seq,sensor,int(sensor>28*256),int(120+80*math.cos(i/17)),rnd.getrandbits(32))
    out+=body+struct.pack(">H",binascii.crc_hqx(body,0xffff))
(root/"telemetry.bin").write_bytes(out)
fields="""同步字|0|32|HEX|BE|1|0||
帧计数|32|16|U|BE|1|0||
温度|48|16|I|BE|0.00390625|0|°C|
状态|64|8|U|BE|1|0||0=正常,1=高温
幅度|72|8|U|BE|1|0|mV|
载荷|80|32|HEX|BE|1|0||
校验|112|16|CRC16|BE|1|0||
"""
(root/"telemetry.brfields").write_bytes(fields.encode())
(root/"telemetry.brproj").write_bytes(("BRPROJECT1\ntelemetry.bin\n65536 0 128 0 8 0 0 0 4 0 2\n"+"".join("F "+v+"\n" for v in fields.splitlines())+"B 10368 第一次计数跳变\nB 15488 重复计数值\nT rev | xor:55AA\n").encode())
s=[1]*15
while len(s)<65536:s.append(s[-15]^s[-1])
for at,n in [(500,2),(1280,1),(6030,4),(7803,1),(15101,14),(21648,8),(25790,3),(30401,28),(43102,12),(48212,3),(55891,20),(64300,3)]:
    for i in range(n):s[at+i]^=1
(root/"prbs15.bin").write_bytes(bytes(int("".join(map(str,s[i:i+8])),2) for i in range(0,len(s),8)))

raw = "".join(f"{b:08b}" for b in out)
slip = raw[:1279]+"0"+raw[1279:2431]+raw[2432:]
(root/"telemetry-slip.bin").write_bytes(int(slip, 2).to_bytes(len(out), "big"))
reference = out[:4096]
(root/"sample-128bit.bin").write_bytes(reference)
for j in [128, *range(512,544), 983]:
    reference[j//8] ^= 128 >> (j%8)
(root/"sample-errors.bin").write_bytes(reference)
