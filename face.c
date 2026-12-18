#include <linux/fb.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>
#include "font.h"
static uint32_t canvas[960][540];
static void oval(int x,int y,int a,int b,unsigned c){
 for(int j=-b;j<=b;j++)for(int i=-a;i<=a;i++)
 if(i*i*b*b+j*j*a*a<=a*a*b*b)canvas[y+j][x+i]=c;
}
static void label(char *s,int y,int k,unsigned c){
 int n=strlen(s);if(n>44/k)n=44/k;
 for(int i=0;i<n;i++)if(s[i]>=32&&s[i]<=126)
 for(int j=0;j<24*k;j++)for(int x=0;x<12*k;x++)
 if(glyph[s[i]-32][j/k]&(1<<(x/k)))canvas[y+j][270-6*k*n+i*12*k+x]=c;
}
int main(int argc,char **argv){
 struct fb_var_screeninfo v;struct fb_fix_screeninfo f;
 int fd=-1; char *mem=NULL;
 if(argc==1){
 fd=open("/dev/fb0",O_RDWR);
 if(fd<0||ioctl(fd,FBIOGET_VSCREENINFO,&v)||ioctl(fd,FBIOGET_FSCREENINFO,&f)||
 v.xres!=540||v.yres!=960||v.bits_per_pixel!=32||v.red.offset||v.green.offset!=8||v.blue.offset!=16||f.line_length<2160)return 1;
 mem=mmap(NULL,f.smem_len,PROT_WRITE,MAP_SHARED,fd,0);if(mem==MAP_FAILED)return 2;
 }
 char s[128];while(fgets(s,sizeof s,stdin)){
 s[strcspn(s,"\n")]=0;
 unsigned bg=0xff20140c,c=*s=='L'?0xff80ecff:*s=='E'?0xff787aff:0xffddf054;
 for(int y=0;y<960;y++)for(int x=0;x<540;x++)canvas[y][x]=bg;
 label("D E S K B O T",80,2,c);
 for(int x=165;x<=375;x+=210){
 oval(x,351,40,74,c);oval(x-10,318,10,14,0xffffffff);}
 oval(270,462,56,37,c);if(*s!='S')oval(270,446,61,40,bg);
 label(s,602,strlen(s)>22?1:2,0xffffffff);
 label("GIU DE NOI",771,2,c);label("CHAM GOC TREN PHAI DE THOAT",888,1,0xffb6a293);
 for(int i=-12;i<=12;i++){oval(498+i,42+i,2,2,c);oval(498+i,42-i,2,2,c);}
 if(argc>1){fwrite(canvas,1,sizeof canvas,stdout);continue;}
 if(ioctl(fd,FBIOGET_VSCREENINFO,&v)||v.xoffset||v.yoffset>f.smem_len/f.line_length||960>f.smem_len/f.line_length-v.yoffset)return 3;
 for(int y=0;y<960;y++)memcpy(mem+(v.yoffset+y)*f.line_length,canvas[y],2160);
 }return 0;
}
