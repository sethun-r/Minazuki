const vertex=`#version 300 es
out vec2 uv;
void main(){uv=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(uv*2.-1.,0,1);}`
const header=`#version 300 es
precision highp float;
in vec2 uv;
out vec4 color;
uniform sampler2D noiseMap,actor,water,letters,scene;
uniform vec2 grid;
uniform float t,aspect,phase,dt,particles,blood,glow,fog,light,motion,density;
uniform int state, neutral;
vec3 palette(vec3 c, float redMix) {
    // Preserve the legibility of the blade and the glyph highlights in grayscale.
    float g = dot(c,vec3(.30,.59,.11))*.7 + max(c.r,max(c.g,c.b))*.3;
    return neutral==1 ? mix(vec3(g),c,redMix) : c;
}
float n(vec2 p){return texture(noiseMap,(p+.5)/256.).r;}
float fb(vec2 p){return .55*n(p)+.28*n(p*2.14)+.17*n(p*4.31);}
float sat(float x){return clamp(x,0.,1.);}
float S(float a,float b,float x){float f=sat((x-a)/(b-a));return f*f*(3.-2.*f);}
float bell(float x){return exp(-abs(x));}
`
// Advect dye and velocity, replenish from bottom, diffuse across neighbours.
const fluid=header+`
void main(){
vec2 dx=vec2(1./320.,0),dy=vec2(0,1./180.);
vec2 p=(uv-.5)*vec2(aspect,1.);
vec2 v=texture(water,uv).gb-.5;
vec2 curl=vec2(n(p*7.+t*.23)-.5,fb(p*vec2(31,4)+vec2(0,t))-.24);
v=mix(v,vec2(curl.x*.18,-curl.y),min(1.,dt*6.));
vec2 q=uv-v*dt;
float d=texture(water,q).r;
float avg=(texture(water,q+dx).r+texture(water,q-dx).r+texture(water,q+dy).r+texture(water,q-dy).r)*.25;
d=mix(d,avg,min(1.,dt*15.))*exp(-dt*1.3);
float src=S(.17,.29,p.y)*S(.16,.39,abs(p.x))*S(.34,.81,fb(p*vec2(53.,6.)+vec2(0,t*.55)));
color=vec4(max(src,d),v+.5,1.);
}`
const compose=header+`
const vec3 ice=vec3(.79,.96,.95),red=vec3(1.,.008,.137),rose=vec3(1.,.19,.26);
float dust(vec2 p,float count,float speed){
vec2 a=p*count+vec2(0,t*speed);
vec2 id=floor(a);float r=n(id*3.1);
vec2 loc=fract(a)-.5-vec2(sin(t*.7+r*84.),cos(r*52.))*.34;
return step(1.-.14*particles,r)*bell(length(loc*vec2(1.,.62))*14.)*(.5+.5*sin(123.*r+t));
}
void main(){
vec2 p=(uv-.5)*vec2(aspect,1);
float seed=n(floor(gl_FragCoord.xy));
bool rev=state==3;
float f=state==0?0.:state==2?1.:rev?1.-S(.05,2.25,phase):S(.35,1.87,phase);
float radius=length(vec2(.5*aspect,.5));
float dist=length(p)*(1.+(fb(p*9.+t*.34)-.5)*.39);
float dif=dist-mix(-.08,radius*1.25,f);
float b=S(.037,-.037,dif);
float edge=bell(42.*dif)*S(.0,.04,f)*S(1.,.9,f);
float intro=state==1?S(0.,.32,phase)*S(.88,.35,phase):0.;
float burst=state==1?S(.55,1.75,phase)*S(3.5,2.,phase):0.;
float rise=state==2?1.:state==1?S(1.15,2.55,phase):rev?S(1.86,0.,phase):0.;
vec2 dir=p/max(.00001,length(p));
p+=dir*edge*(.018+.025*seed)*(rev?-1.:1.)+intro*(seed-.5)*.006;
float x=p.x,y=p.y,h=y-.174;
float ax=abs(x);
float smoke=fb(p*vec2(5.,9.)+vec2(t*.19,-t*.13));
float pulse=.94+.06*sin(t*1.67);
float halo=bell(length(p*vec2(4.8,3.5)));
float g=bell((h+.006)*10.)*(.21+smoke)*fog;
float liquid=texture(water,p/vec2(aspect,1)+.5).r;
float lanes=.55+.45*sin(ax*31.+.5+1.5*n(vec2(x*8.,0)));
float vertical=fb(vec2(x*104.+.48*smoke,y*6.+t*1.42));
float streak=n(vec2(317.*x+smoke,y*3.+t*1.9));
float column=S(.205,.33,ax)*(.22+lanes)*S(.305,.18,y);
float base=column*S(.45,.81,vertical)*(.36+1.62*pow(n(vec2(x*69.,y*32.+t)),3.))*(.3+streak)*S(.21,-.15,y);
float top=.27-rise*(.28+.55*lanes+.18*liquid);
float falls=column*S(top-.13,top+.22,y)*(vertical*vertical*(.21+streak*1.4)+liquid*.94);
float mist=g*(.51+smoke)+halo*smoke*.84;
vec3 norm=ice*(.013*smoke+mist*.25+base*1.38+halo*.13);
vec3 bank=red*(mist*.54+falls*(1.1+burst)+.12*smoke*smoke+liquid*.38)*pulse;
bank+=rose*pow(max(0.,falls),3.)*.35;
vec3 c=mix(norm,bank,b);
float floorY=y-.291;
if(h>0.){
vec2 z=vec2(x,h);
vec2 lake=vec2(x*6.,h*32.)/(h+.23);
float ripple=fb(lake+vec2(.15*t,-t*.88));
float folds=fb(lake*2.5+ripple*3.+t*.29);
float pool=bell(length(vec2(x*4.,floorY*27.)));
float ref=texture(actor,vec2(x/.59+.5+.065*(folds-.5),1.-floorY*1.66)).r*step(0.,floorY);
float l=(.18+ripple)*S(.21,.78,folds)*(.26+.5*bell(x*2.))+ref*.27;
vec3 stone=ice*l*(1.-pool*.93)+red*pool*.23;
vec3 sea=red*(.13+l*.62+smoke*.33+pool*.08+falls*.6)+rose*S(.66,.94,folds)*.49;
c=mix(c,mix(stone,sea,b),S(0.,.092,h)*(.84+.16*folds));
}
float spark=2.4*dust(p*(rev?1.+2.*phase:1.),18.,.74+2.5*rise)+dust(p,39.,.52+2.*rise)*.54;
c+=mix(ice,rose,b)*spark*(.82+b*1.75);
c*=1.-.56*intro;
c+=red*(edge*(.82+seed)+halo*(intro+burst)*1.3)*glow;
c*=1.-.68*S(.36,.74,length(p/vec2(aspect,1)));
float energy=rev?S(1.58,2.08,phase)*S(2.5,2.08,phase):0.;
// Raised hands at +/- .246, drooping blade at centre.
float u=ax/.246;
float blade=.122-.345*(1.-sqrt(max(0.,1.-u*u)));
float sd=abs(length(vec2(u,max(0.,y+.223)/.345))-1.)*.27+max(0.,-.223-y);
float flow=.7+.3*sin(t*4.-u*21.);
float strength=(.41+b*.81+energy*1.5+burst*.4)*blood;
float trails=0.;
for(int i=0;i<12;i++){
float j=float(i);
float k=(mod(j,2.)*2.-1.)*(.079+.166*fract(j*.618+.29));
float sy=.122-.345*(1.-sqrt(1.-pow(abs(k)/.246,2.)));
float age=fract(t*(.31+.032*j)+j*.57);
float gy=.276+.032*sin(j*32.);
float drop=mix(sy,gy,age*age);
float dx=abs(x-k);
float tail=sy+(gy-sy)*(.22+.78*b)*(.66+.32*sin(j*21.+t));
float cord=S(.006,.0004,dx)*S(sy-.005,sy+.008,y)*S(tail+.005,tail-.022,y);
float dotD=length(vec2(dx,(y-drop)*.47));
float ring=length(vec2(x-k,(y-gy)*4.));
float impact=bell((ring-age*.094)*390.)*S(.72,.0,age);
float amount=i<4?1.:b;
trails+=amount*(cord+bell(dotD*310.));
c=mix(c,red*.23,cord*.91*amount);
c+=strength*amount*(red*(cord*.27+bell(dotD*275.)*1.9)+mix(ice,rose,b)*impact*.94);
}
// Fixed skeleton, deformation limited to cloth edges and loose hair.
vec2 a=p/.59+.5;
float loose=S(.31,.84,a.y);
float power=motion*(1.+b*.92+burst);
a.x+=power*(.009*sin(t*1.28+9.*a.y)*loose*S(1.,.86,a.y)+.004*sin(t*1.62+13.*a.y)*S(.04,.085,ax)*S(.14,.09,ax));
a.y+=motion*.0037*sin(t*1.69)*S(.75,.2,a.y)*S(.25,.15,ax);
a.y+=.007*power*sin(23.*a.x+t)*loose*S(.046,.09,ax);
if(max(abs(a.x-.5),abs(a.y-.5))<.5){
vec4 who=texture(actor,a);
float rim=1.-min(texture(actor,a+vec2(.006,.005)).a,texture(actor,a-vec2(.006,.005)).a);
float shade=who.r*(.94-.18*S(.29,.83,a.y)+.07*sin(a.x*62.+t*.65));
vec3 robe=mix(ice*shade*1.34,vec3(1.,.58,.61)*shade*(1.+.16*pulse)+red*shade*.24,b);
robe+=mix(ice*.35,rose*.9,b)*rim*glow;
c=mix(c,robe,who.a);
}
c=mix(c,red*(.21+.23*flow),sat(trails*1.4)*sat(blood));
c+=red*strength*glow*(bell(sd*68.)*(.42+flow*.42)+bell(sd*22.)*.21);
c=mix(c,rose*strength*1.28,S(.007,.002,sd));
c+=vec3(1.,.67,.69)*strength*S(.003,.0,sd)*flow;
c*=light*(.91+.14*seed+.045*sin(seed*78.+t*3.));
float lum=max(c.r,max(c.g,c.b));
float index=floor(clamp(pow(lum,.72)*13.*density+seed*3.,0.,17.));
if(lum<.021)index=0.;
else if(seed>.86&&lum>.09)index=19.+floor(17.*fract(seed*43.));
if(sd<.005)index=16.;
color=vec4(palette(min(c*1.46,vec3(1.)),max(b,max(edge,intro))),index/255.);
}`
const printASCII=header+`
void main(){
vec2 cell=vec2(uv.x,1.-uv.y)*grid;
vec4 data=texelFetch(scene,ivec2(cell),0);
float glyph=floor(data.a*255.+.5);
vec2 local=(fract(cell)-.5)*vec2(.77,.84)+vec2(.4375,.45);
// Nested glyphs preserve the eyes and mouth in the small portrait.
vec2 pp=(vec2(uv.x,1.-uv.y)-.5)*vec2(aspect,1.);
if(abs(pp.x)<.027 && abs(pp.y+.232)<.044 && grid.y>155.){
 vec2 tiny=cell*2.;
 vec2 a=((floor(tiny)+.5)/(grid*2.)-.5)*vec2(aspect,1.)/.59+.5;
 a.y+=motion*.0037*sin(t*1.69)*S(.75,.2,a.y);
 float detail=textureLod(actor,a,1.).r;
 float warm=state==2?1.:state==1?S(.66,1.,phase):state==3?S(1.9,1.35,phase):0.;
 data.rgb=palette(mix(vec3(.79,.96,.95),vec3(1.,.61,.63),warm)*detail*light*.94,warm);
 glyph=detail>.46?15.:detail>.18?12.:4.;
 local=(fract(tiny)-.5)*vec2(.77,.84)+vec2(.4375,.45);
}
float mask=texture(letters,vec2((glyph+local.x)/36.,local.y)).r;
color=vec4(data.rgb*min(1.,mask*2.5),1.);
}`
