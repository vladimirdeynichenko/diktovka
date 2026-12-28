import wave,array,random,math,sys
random.seed(1)
for n in ("simple","it"):
    w=wave.open(f"{sys.argv[1]}/{n}.wav"); p=w.getparams(); a=array.array('h',w.readframes(p.nframes))
    r=math.sqrt(sum(v*v for v in a)/len(a)); s=r*10**(-10/20)
    b=array.array('h',(max(-32768,min(32767,int(v+random.gauss(0,s)))) for v in a))
    o=wave.open(f"{sys.argv[1]}/{n}_noise.wav","wb"); o.setparams(p); o.writeframes(b.tobytes())
