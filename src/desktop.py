"""Portable Tk front end embedded by Rust. No network access or third-party modules."""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path
import tkinter as tk
from tkinter import ttk, filedialog, simpledialog, messagebox, font

EXE = Path(sys.argv[1])
TEST = sys.argv[2:] == ["--smoke-test"]
SAMPLES = EXE.parent / "samples"
if not SAMPLES.is_dir():
    SAMPLES = Path.cwd() / "samples"
CONFIG = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config") / "bitraster" / "view.json"
MOD = "Command" if sys.platform == "darwin" else "Control"
PAPER, INK, SLATE, TEAL = "#f5f8fb", "#142945", "#435e79", "#007366"
MODES = ("Hex + ASCII", "Bitmap", "Bits")
def encode(path):
    return os.fsencode(path).hex()

class Viewer:
    def __init__(self, root):
        self.root = root
        root.title("BitRaster")
        root.geometry("1120x742")
        root.minsize(900, 510)
        root.configure(bg=PAPER)
        self.worker = subprocess.Popen([str(EXE), "--worker"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.bits = self.top = self.col = self.caret = 0
        self.file = self.pending = None
        self.dirty = False
        self.results = []
        self.page, self.across = 1, 128
        self.prefs = {}
        if not TEST and CONFIG.is_file():
            try:
                settings = json.loads(CONFIG.read_text(encoding="utf8"))
                if isinstance(settings, dict):
                    self.prefs = settings
            except (OSError, ValueError):
                pass
        self.mode = tk.StringVar(value=MODES[0])
        self.width = tk.StringVar(value="128")
        self.scale = tk.StringVar(value="4")
        self.offset = tk.StringVar(value="0")
        self.inv, self.lsb = tk.IntVar(), tk.IntVar()
        self.status = tk.StringVar(value="Open a binary capture or try the sample.")
        self.info = tk.StringVar(value="No document")
        self.word = tk.StringVar(value="D3A57C96")
        self.unit = tk.StringVar(value="HEX")
        self.tol = tk.StringVar(value="0")
        self.restore()
        self.layout()
        root.protocol("WM_DELETE_WINDOW", self.close)
        for key, action in (("o", self.choose), ("z", lambda:self.history("undo")),
                            ("s", self.save), ("1", lambda:self.switch("Bitmap")),
                            ("5", lambda:self.switch(MODES[0])), ("g", self.focus_offset),
                            ("f", lambda:self.searchbox.focus_set())):
            root.bind("<"+MOD+"-"+key+">", lambda e, fn=action: fn())
        root.bind("<F1>", lambda e:self.help())
        root.report_callback_exception = self.error

    def error(self, cls, err, trace):
        if TEST:
            import traceback
            traceback.print_exception(cls,err,trace)
            os._exit(1)
        self.status.set(str(err))
        messagebox.showerror("BitRaster", str(err), parent=self.root)

    def restore(self):
        p = self.prefs
        if p.get("mode") in MODES:
            self.mode.set(p["mode"])
        for key, var, hi in [("width",self.width,2**63-1),("scale",self.scale,32)]:
            val=p.get(key)
            if type(val) is int and 1 <= val <= hi:
                var.set(str(val))
        for key,var in (("lsb",self.lsb),("invert",self.inv)):
            var.set(int(p.get(key)==1))

    def settings(self):
        width,zoom=self.params()
        return dict(width=width,scale=zoom,mode=self.mode.get(),lsb=self.lsb.get(),invert=self.inv.get())

    def persist(self):
        if TEST:
            return
        CONFIG.parent.mkdir(exist_ok=True,parents=True)
        with tempfile.NamedTemporaryFile("w", dir=str(CONFIG.parent), delete=False) as tmp:
            json.dump(self.settings(),tmp)
        os.replace(tmp.name, str(CONFIG))

    def bar(self, bg):
        bar=tk.Frame(self.root,bg=bg,padx=14,pady=8)
        bar.pack(fill="x")
        return bar

    def layout(self):
        header=self.bar(INK)
        tk.Label(header,text="BitRaster",bg=INK,fg="white",font=("Helvetica",17,"bold")).pack(side="left",padx=(0,22))
        for title,fn in [("Open…", self.choose), ("Sample",lambda:self.open(SAMPLES/"telemetry.bin")),
                         ("Save as…",self.save), ("Help",self.help)]:
            ttk.Button(header,text=title,command=fn,width=9).pack(side="left",padx=2)
        tk.Label(header,textvariable=self.info,bg=INK,fg="#cfe1f5",anchor="e").pack(side="right",fill="x",expand=True)
        b=self.bar(PAPER)
        def label(s):
            tk.Label(b,text=s,bg=PAPER,fg=SLATE).pack(side="left",padx=(10,4))
        def entry(var, w, fn):
            box=ttk.Entry(b,textvariable=var,width=w)
            box.pack(side="left")
            box.bind("<Return>",lambda e:fn())
            box.bind("<"+MOD+"-a>",lambda e:(box.select_range(0,"end"),"break")[1])
            return box
        def combo(var,vals,w):
            box=ttk.Combobox(b,textvariable=var,values=vals,width=w,state="readonly")
            box.pack(side="left")
            box.bind("<<ComboboxSelected>>",lambda e:self.apply())
        combo(self.mode,MODES,12)
        label("Bits / row")
        entry(self.width,10,self.apply)
        label("px / bit")
        combo(self.scale,[1,2,3,4,5,6,8,10,12,16,24,32],3)
        label("Bit offset")
        self.offsetbox=entry(self.offset,14,self.jump)
        ttk.Button(b,text="Go",width=4,command=self.jump).pack(side="left",padx=5)
        for title,var in (("LSB first",self.lsb),("Invert",self.inv)):
            ttk.Checkbutton(b,text=title,variable=var,command=self.apply).pack(side="left",padx=4)
        b=self.bar(PAPER)
        combo(self.unit,["HEX","Bits"],5)
        self.searchbox=entry(self.word,19,self.find)
        label("Tolerance")
        entry(self.tol,3,self.find)
        for title,fn in [("Find",self.find),("Frame scan",self.scan),("Compare",self.compare),
                        ("PRBS",lambda:self.quality("prbs")),("Edit",self.edit),
                        ("Undo",lambda:self.history("undo")),("Redo",lambda:self.history("redo"))]:
            ttk.Button(b,text=title,width=len(title)+2,command=fn).pack(side="left",padx=2)
        tk.Label(self.root,textvariable=self.status,anchor="w",bg=TEAL,fg="white",padx=16,pady=8).pack(side="bottom",fill="x")
        panel=tk.Frame(self.root,bg=PAPER)
        panel.pack(side="right",fill="y",padx=(4,12),pady=(0,12))
        tk.Label(panel,text="RESULTS",anchor="w",bg=PAPER,fg=SLATE,pady=6).pack(fill="x")
        self.list=tk.Listbox(panel,bg="white",fg=INK,width=23,selectbackground=TEAL,relief="flat",highlightthickness=0)
        self.list.pack(side="left",fill="y")
        y=ttk.Scrollbar(panel,command=self.list.yview)
        y.pack(side="right",fill="y")
        self.list.configure(yscrollcommand=y.set)
        self.list.bind("<<ListboxSelect>>",self.select)
        frame=tk.Frame(self.root)
        frame.pack(fill="both",expand=True,padx=(14,4),pady=(0,12))
        frame.rowconfigure(0,weight=1)
        frame.columnconfigure(0,weight=1)
        self.v=ttk.Scrollbar(frame,command=lambda *args:self.scroll(True,*args))
        self.h=ttk.Scrollbar(frame,orient="horizontal",command=lambda *args:self.scroll(False,*args))
        self.v.grid(row=0,column=1,sticky="ns")
        self.h.grid(row=1,column=0,sticky="ew")
        c=self.canvas=tk.Canvas(frame,background="white",highlightthickness=0,takefocus=True)
        c.grid(row=0,column=0,sticky="nsew")
        self.font=font.nametofont("TkFixedFont").copy()
        self.font.configure(size=11)
        self.cw=self.font.measure("0")
        self.line=self.font.metrics("linespace")+7
        self.left=17*self.cw+22
        c.bind("<Configure>",lambda e:self.schedule())
        c.bind("<Button-1>", self.click)
        for event in ("<MouseWheel>","<Button-4>","<Button-5>"):
            c.bind(event,self.wheel)
        for event,step in [("<Prior>",-1),("<Next>",1)]:
            c.bind(event,lambda e,d=step:self.scroll(True,"scroll",d,"pages"))

    def rpc(self,*args):
        line="\t".join(str(v).replace("\t"," ").replace("\n"," ") for v in args)+"\n"
        self.worker.stdin.write(line.encode("utf8"))
        self.worker.stdin.flush()
        response=self.worker.stdout.readline().decode("utf8").rstrip("\r\n")
        if not response.startswith("="):
            raise ValueError(response[1:] or "The analysis worker stopped.")
        return response[1:]

    def params(self):
        width,zoom=int(self.width.get()),int(self.scale.get())
        if width<1 or width>2**63-1 or zoom<1 or zoom>32:
            raise ValueError("Enter a positive row width and a zoom from 1 to 32.")
        return width,zoom

    def query(self,op,at,*args):
        if not self.file:
            raise ValueError("Open a file first.")
        return self.rpc(op,at,self.lsb.get(),self.inv.get(),self.params()[0],*args)

    def confirm(self):
        return not self.dirty or messagebox.askyesno("Unsaved changes","Discard edited bits and continue?")

    def choose(self):
        name=filedialog.askopenfilename()
        if name:
            self.open(Path(name))

    def open(self,path):
        if not self.confirm():
            return
        self.bits=int(self.rpc("open",encode(path)))
        self.top=self.caret=self.col=0
        self.offset.set("0")
        self.file=path
        self.dirty=False
        self.clear()
        self.status.set("Opened {}   ·   {:,} bits".format(path.name,self.bits))
        self.schedule()

    def schedule(self):
        if self.pending:
            self.root.after_cancel(self.pending)
        self.pending=self.root.after_idle(self.draw)

    def draw(self):
        self.pending=None
        c=self.canvas
        c.delete("all")
        w,h=c.winfo_width(),c.winfo_height()
        if not self.bits:
            c.create_text(w//2,h//2-16,text="Open a capture" if not self.file else "Empty file",fill=INK,font=("Helvetica",20,"bold"))
            c.create_text(w//2,h//2+22,text="Try Sample to explore 512 synthetic frames",fill=SLATE)
            return
        width,z=self.params()
        bitmap=self.mode.get()=="Bitmap"
        hexdump=self.mode.get()==MODES[0]
        dy=z if bitmap else self.line
        self.page=min(8192,max(1,(h-32)//dy))
        room=max(1,w-self.left-10)
        span=room//z if bitmap else (8*max(1,(room//self.cw-3)//4) if hexdump else room//self.cw)
        self.across=max(1,min(width,span,16384,16_777_216//self.page))
        self.col=min(self.col,width-self.across)
        self.top=min(self.top,self.bits-1)
        rows=(self.bits-1-self.top)//width+1
        count=min(self.page,rows)
        self.v.set(self.top/self.bits,min(1,(self.top+count*width)/self.bits))
        self.h.set(self.col/width,(self.col+self.across)/width)
        self.info.set("{}{}    ·    {:,} bits".format("* " if self.dirty else "", self.file.name[-26:],self.bits))
        c.create_rectangle(0,0,self.left-8,h,fill="#eff4f8",outline="")
        c.create_rectangle(0,0,w,30,fill="#e3ecf4",outline="")
        def text(x,y,s,color=INK):
            c.create_text(x,y,text=s,font=self.font,fill=color,anchor="nw")
        text(9,5,"BIT OFFSET",SLATE)
        if bitmap:
            step=max(8,8*((self.cw*len(str(width))+22+8*z-1)//(8*z)))
            for j in range(0,self.across,step):
                text(self.left+j*z,5,str(self.col+j),SLATE)
        else:
            text(self.left,5,("HEX   /   ASCII" if hexdump else "BITS")+"    +"+str(self.col),SLATE)
        start=self.top+self.col
        values=self.query("read",start,self.across,count).split() if start<self.bits else []
        raster=bytearray()
        ink=(b"\xf6\xf9\xfc",b"\x12\x2d\x48")
        colors=[b"".join(ink[int(v)] for v in format(i,"08b")) for i in range(256)]
        for i,s in enumerate(values):
            pos=start+i*width
            n=min(self.bits-pos,self.across)
            y=32+i*dy
            if not bitmap or i%max(1,(self.line+dy-1)//dy)==0:
                text(9,y,str(pos),SLATE)
            buf=bytes.fromhex(s)
            if bitmap:
                raster.extend(b"".join(colors[b] for b in buf)[:n*3])
                raster.extend(b"\xde\xe8\xf1"*(self.across-n))
            else:
                if i%2:
                    c.create_rectangle(self.left-6,y,w,y+dy,fill="#f6f9fc",outline="")
                if hexdump:
                    line=" ".join("{:02X}".format(b) for b in buf)
                    text(self.left,y,line)
                    text(self.left+(3*((self.across+7)//8)+1)*self.cw,y,"".join(chr(b) if 32<=b<127 else "." for b in buf),TEAL)
                else:
                    text(self.left,y,"".join(format(b,"08b") for b in buf)[:n])
        if bitmap and raster:
            header="P6\n{} {}\n255\n".format(self.across,len(values)).encode()
            img=tk.PhotoImage(data=header+bytes(raster),format="PPM")
            self.photo=img.zoom(z,z)
            c.create_image(self.left,32,image=self.photo,anchor="nw")
        row,col=divmod(self.caret-self.top,width)
        col-=self.col
        if 0<=row<count and 0<=col<self.across:
            x=self.left+(col*z if bitmap else (col//8*3 if hexdump else col)*self.cw)
            y=32+row*dy
            c.create_rectangle(x-1,y,x+(z if bitmap else self.cw*(2 if hexdump else 1)),y+dy,outline="#e87319",width=2)

    def clear(self):
        self.results=[]
        self.list.delete(0,"end")

    def scroll(self,vertical,kind,amount,units=None):
        if not self.bits:
            return
        width,_=self.params()
        size=(self.bits+width-1)//width if vertical else width
        shown=self.page if vertical else self.across
        start=self.top//width if vertical else self.col
        if kind=="moveto":
            start=round(float(amount)*size)
        else:
            start+=int(amount)*(max(1,shown-1) if units=="pages" else 1)
        start=max(0,min(start,max(0,size-shown)))
        if vertical:
            self.top=min(self.bits-1,start*width+self.top%width)
        else:
            self.col=start
        self.schedule()

    def wheel(self,event):
        direction=-1 if event.num==4 or event.delta>0 else 1
        if event.state&4 and self.mode.get()=="Bitmap":
            self.scale.set(str(max(1,min(32,int(self.scale.get())-direction))))
            self.apply()
        else:
            self.scroll(not (event.state&1),"scroll",direction*3,"units")

    def focus_offset(self):
        self.offsetbox.focus_set()
        self.offsetbox.select_range(0,"end")

    def jump(self,pos=None):
        if pos is None:
            s=self.offset.get().strip()
            pos=int(s,16 if s.lower().startswith("0x") else 10)
        if pos<0 or pos>=self.bits:
            raise ValueError("Offset outside the file.")
        self.caret=self.top=pos
        self.col=0
        self.offset.set(str(pos))
        self.schedule()

    def click(self,event):
        self.canvas.focus_set()
        x,y=event.x-self.left,event.y-32
        if min(x,y)<0 or not self.file:
            return
        width,z=self.params()
        if self.mode.get()=="Bitmap":
            row,col=y//z,x//z
        else:
            row,col=y//self.line,x//self.cw
            if self.mode.get()==MODES[0]:
                ascii_col=3*((self.across+7)//8)+1
                col=8*(col//3 if col<ascii_col else col-ascii_col)
        pos=self.top+row*width+self.col+col
        if col<self.across and pos<self.bits:
            self.caret=pos
            self.offset.set(str(pos))
            self.status.set("Bit {:,}   ·   Byte 0x{:X} + {}   ·   Column {:,}".format(pos,pos//8,pos%8,self.col+col))
            self.schedule()

    def switch(self,mode):
        self.mode.set(mode)
        self.apply()

    def apply(self):
        self.params()
        self.col=0
        self.clear()
        self.schedule()
        self.persist()

    def find(self):
        raw=self.query("find",0,self.word.get(),int(self.unit.get()=="HEX"),int(self.tol.get()))
        total,period,*positions=map(int,raw.split())
        self.clear()
        for pos in positions:
            self.list.insert("end","  bit {:,}".format(pos))
            self.results.append((pos,None))
        if self.results:
            self.jump(self.results[0][0])
        self.status.set("{:,} hits   ·   Showing {:,}   ·   Most common gap {} bits".format(total,len(positions),period or "—"))

    def scan(self):
        result=self.query("discover",0)
        self.clear()
        for entry in result.split("|") if result else []:
            width,at,code=entry.split()
            self.list.insert("end","  {} b   {}".format(width,code))
            self.results.append((int(at),width))
        self.status.set("Select a candidate to align the rows." if result else "No repeating word found in the scan window.")

    def select(self,event):
        pick=self.list.curselection()
        if pick:
            pos,width=self.results[pick[0]]
            if width:
                self.width.set(width)
                self.mode.set("Bitmap")
            self.jump(pos)

    def compare(self):
        ref=filedialog.askopenfilename(title="Select equal-length, bit-aligned reference")
        if ref:
            self.quality("compare",encode(ref))

    def quality(self,op,*args):
        data=self.query(op,0,*args)
        err,n,bad,frames,first,name=data.split(" ",5)
        self.clear()
        if first!="-":
            self.results.append((int(first),None))
            self.list.insert("end","  First error: "+first)
        self.status.set("{}   ·   BER {}/{} = {:.5g}   ·   Bad frames {}/{}".format(name,err,n,int(err)/int(n),bad,frames))
        return int(err),int(n)

    def edit(self):
        word=simpledialog.askstring("Overwrite bits","Binary digits starting at bit {} (MSB mode)".format(self.caret))
        if word:
            self.history("replace",word)

    def history(self,op,*args):
        self.dirty=self.query(op,self.caret,*args)=="1"
        self.clear()
        self.schedule()
        self.status.set("In-memory edits. Save as a new file to keep your changes." if self.dirty else "Revision restored.")

    def save(self):
        if not self.file:
            return
        name=filedialog.asksaveasfilename(title="Save raw data under a new name",defaultextension=".bin")
        if name:
            self.query("save",0,encode(name))
            self.dirty=False
            self.status.set("Saved a copy to "+name)
            self.schedule()

    def help(self):
        messagebox.showinfo("BitRaster  /  Quick start",
            "Open Sample. Select Bitmap and set Bits / row to 128.\n"
            "Find D3A57C96 in HEX, or use ? for an unknown digit.\n"
            "Frame scan suggests widths. Select a result to align the image.\n\n"
            "Go takes a decimal or 0x-prefixed bit index. Shift + wheel pans.\n"
            "Ctrl + wheel changes bitmap zoom. Click a cell to edit it.\n\n"
            "Compare needs an aligned, equal-length raw reference. PRBS\n"
            "estimates a sequence from the first 2048 bits. Both start at 0.\n"
            "Save as writes a new raw file. Display inversion and bit order\n"
            "are view settings and are never applied to saved bytes.")

    def close(self):
        if self.confirm():
            try:
                self.persist()
            except (ValueError,OSError) as exc:
                if not messagebox.askyesno("Settings",str(exc)+"\nExit without saving settings?"):
                    return
            self.worker.stdin.close()
            self.worker.wait(timeout=5)
            self.root.destroy()

def smoke(app):
    app.width.set("128")
    app.open(SAMPLES/"sample-errors.bin")
    app.root.update()
    assert app.canvas.find_all() and app.bits==32768
    app.switch("Bitmap")
    app.root.update()
    assert app.photo.width()>0
    app.tol.set("1")
    app.find()
    assert len(app.results)==255
    assert app.quality("compare",encode(SAMPLES/"sample-128bit.bin"))==(34,32768)
    app.history("replace","00000000")
    assert app.query("read",0,8,1)=="00"
    app.history("undo")
    assert app.query("read",0,8,1)=="d3"
    app.open(SAMPLES/"prbs15.bin")
    assert app.quality("prbs")== (99,65536)
    app.root.update()
    app.close()
    print("BitRaster Tk smoke test passed",flush=True)

root=tk.Tk()
app=Viewer(root)
if TEST:
    smoke(app)
else:
    if len(sys.argv)>2:
        root.after_idle(lambda:app.open(Path(sys.argv[2])))
    root.mainloop()
