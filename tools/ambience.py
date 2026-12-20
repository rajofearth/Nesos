"""Create original looping mono sources. Run from the repository root."""
import subprocess
import numpy as np
from scipy.signal import butter, sosfilt
rng = np.random.default_rng(710239)
rate = 32000
t = np.arange(rate * 32) / rate
def band(a,b):
    y=sosfilt(butter(3,[a,b],fs=rate,btype='bandpass',output='sos'),rng.normal(size=len(t)))
    return y/y.std()
def save(name,y):
    y[:2400]+=y[-2400:]*(1-np.arange(2400)/2400)
    y=y[:-2400]
    subprocess.run(['ffmpeg','-y','-loglevel','error','-f','f32le','-ar',str(rate),'-ac','1','-i','-','-c:a','libvorbis','-q:a','4','assets/'+name+'.ogg'],input=(y*0.85/max(abs(y))).astype('<f4').tobytes(),check=True)
river=band(110,510)*0.45+band(520,2400)*0.37+band(3000,7000)*0.18
for i in range(2500):
    a=rng.integers(0,len(t)-2400)
    u=t[:2400]
    f=rng.uniform(300,2300)
    river[a:a+2400]+=rng.random()*np.sin(6.283*f*u*(1+u*3))*np.exp(-85*u)
save('brook',river)
trees=band(170,620)*0.28+band(1400,4800)*0.14
trees*=0.6+0.18*np.sin(0.88*t)+0.12*np.sin(3*t)
for a in [2.4,8.8,20.2,27.1]:
    for j in range(3):
        start=int((a+j*0.19)*rate)
        u=t[:4100]
        trees[start:start+len(u)]+=0.11*np.sin(np.pi*u/u[-1])**2*np.sin(6.283*u*(2350+j*290+330*np.sin(22*u)))
save('canopy',trees)
save('breeze',(band(85,320)+band(800,2000)*0.18)*(0.58+0.25*np.sin(0.92*t)+0.12*np.sin(2.15*t)))
