"""Fitted garment sections in the posed MPFB coordinate frame."""
import numpy as np
from scipy.interpolate import PchipInterpolator


def clothes(add):
    def shell(levels, material, joint, folds=0, tilt=0, dip=0):
        levels = np.array(levels)
        n = 96
        t = np.linspace(0,1, max(7,len(levels)*5))[:,None]
        a = (np.arange(n)*2*np.pi/n)[None,:]
        y,w,d,x,z = PchipInterpolator(np.linspace(0,1,len(levels)), levels)(t).T.swapaxes(1,2)
        c,s = np.cos(a),np.sin(a)
        # Folds radiate from the tucked side and bunch above the hem.
        ripple = folds*(.44*np.sin(9*a+7*t)+.22*np.sin(17*a-3*t)
                        +.24*np.sin(24*t+5*a)*(1-t)+.28*np.cos(6*a+3*t))
        X = x+s*(w+ripple)
        Y = y+tilt*s + folds*(.55*np.sin(3*a+1.2)+.4*s) - dip*np.maximum(0,c)**2*(1 if material==2 else t**3)
        Z = z+c*(d+ripple)
        points = np.stack([X,Y,Z],-1).reshape(-1,3)
        k = np.arange(len(points)-n)
        j = k//n*n+(k+1)%n
        faces = np.concatenate([np.stack([k,j,j+n],1),np.stack([k,j+n,k+n],1)])
        add(points,faces,material,joint)

    shell([(.795,.192,.137,-.004,.004),(.816,.194,.139,-.004,.003),
           (.854,.184,.131,-.004,.002),(.9,.162,.112,-.007,.003),
           (1.01,.154,.102,-.003,.001),(1.13,.174,.112,0,.003),
           (1.213,.19,.099,0,-.006),(1.252,.182,.082,0,-.012),
           (1.285,.127,.082,0,-.023),(1.304,.054,.053,0,-.04)],1,"Chest",.008,-.005,.028)
    shell([(1.301,.078,.074,0,-.037),(1.304,.068,.065,0,-.039),
           (1.306,.052,.052,0,-.04)],2,"Chest",.001,-.003,.024)
    shell([(.798,.194,.139,-.004,.004),(.806,.195,.140,-.004,.004)],2,"Chest",.008,-.005)
    shell([(.727,.18,.123,0,.012),(.767,.182,.124,0,.009),
           (.824,.161,.101,0,.004)],3,"Pelvis",.003)
    for side, suffix in [(-1,"L"),(1,"R")]:
        arm = "UpperArm."+suffix
        shell([(1.08,.062,.065,.202*side,.014),(1.15,.07,.075,.188*side,.006),
               (1.213,.072,.079,.164*side,-.005),(1.25,.063,.063,.147*side,-.011),
               (1.271,.043,.051,.127*side,-.018),(1.276,.02,.028,.115*side,-.021)],
              1,arm,.004,-.011*side)
        shell([(1.078,.064,.067,.202*side,.014),(1.091,.065,.069,.2*side,.013)],
              2,arm,.003,-.011*side)
        leg = "Thigh."+suffix
        shell([(.611,.094,.118,.097*side,.013),(.68,.096,.123,.095*side,.012),
               (.739,.096,.126,.091*side,.012),(.776,.082,.112,.086*side,.009)],3,leg,.003,.005*side)
        shell([(.607,.095,.12,.097*side,.013),(.612,.098,.121,.097*side,.013),
               (.631,.097,.123,.096*side,.013)],3,leg,.003,.005*side)
