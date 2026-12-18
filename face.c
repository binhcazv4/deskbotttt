// DeskBot face: GPU (libhybris EGL + hwcomposer window from libj2hwc, like
// PPSSPP on the J2), falls back to writing /dev/fb0 when the GPU is missing.
// stdin: one state per line; "@ROT 0|90|270" turns the picture.
// "./face test" writes one RGBA frame per line to stdout (no screen).
#include <linux/fb.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <dlfcn.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>
#include "font.h"
#define PW 540
#define PH 960
static uint32_t canvas[PW * PH];
static int W = PW, H = PH, rot = 0;
static void px(int x, int y, unsigned c) { if (x >= 0 && y >= 0 && x < W && y < H) canvas[y * W + x] = c; }
static void oval(int x, int y, int a, int b, unsigned c) {
	for (int j = -b; j <= b; j++) for (int i = -a; i <= a; i++)
		if (i * i * b * b + j * j * a * a <= a * a * b * b) px(x + i, y + j, c);
}
static void label(const char *s, int y, int k, unsigned c) {
	int n = strlen(s), max = (W - 12) / (12 * k);
	if (n > max) n = max;
	for (int i = 0; i < n; i++) if (s[i] >= 32 && s[i] <= 126)
		for (int j = 0; j < 24 * k; j++) for (int x = 0; x < 12 * k; x++)
			if (glyph[s[i] - 32][j / k] & (1 << (x / k))) px(W / 2 - 6 * k * n + i * 12 * k + x, y + j, c);
}
static void draw(const char *s) {
	unsigned bg = 0xff20140c, c = *s == 'L' ? 0xff80ecff : *s == 'E' ? 0xff787aff : 0xffddf054;
	for (int i = 0; i < W * H; i++) canvas[i] = bg;
	int land = W > H, cx = W / 2;
	int ey = land ? 170 : 351, ex = land ? 150 : 105, mo = land ? 270 : 462;
	label("D E S K B O T", land ? 24 : 80, 2, c);
	for (int x = cx - ex; x <= cx + ex; x += 2 * ex) { oval(x, ey, 40, 74, c); oval(x - 10, ey - 33, 10, 14, 0xffffffff); }
	oval(cx, mo, 56, 37, c); if (*s != 'S') oval(cx, mo - 16, 61, 40, bg);
	label(s, land ? 340 : 602, strlen(s) > 22 ? 1 : 2, 0xffffffff);
	label("GIU DE NOI", land ? 420 : 771, 2, c);
	label("CHAM GOC TREN PHAI DE THOAT", land ? 490 : 888, 1, 0xffb6a293);
	for (int i = -12; i <= 12; i++) { oval(W - 42 + i, 42 + i, 2, 2, c); oval(W - 42 + i, 42 - i, 2, 2, c); }
}

/* ---- GPU: EGL/GLES2 loaded at run time, no build-time hybris headers ---- */
typedef void *P;
static P (*eGetDisplay)(P); static int (*eInitialize)(P, int *, int *);
static int (*eChooseConfig)(P, const int *, P *, int, int *);
static P (*eCreateWindowSurface)(P, P, P, const int *);
static P (*eCreateContext)(P, P, P, const int *);
static int (*eMakeCurrent)(P, P, P, P); static int (*eSwapBuffers)(P, P);
static unsigned (*gCreateShader)(unsigned); static void (*gShaderSource)(unsigned, int, const char **, const int *);
static void (*gCompileShader)(unsigned); static unsigned (*gCreateProgram)(void);
static void (*gAttachShader)(unsigned, unsigned); static void (*gLinkProgram)(unsigned);
static void (*gUseProgram)(unsigned); static void (*gGetShaderiv)(unsigned, unsigned, int *);
static void (*gGetProgramiv)(unsigned, unsigned, int *);
static int (*gGetAttribLocation)(unsigned, const char *); static int (*gGetUniformLocation)(unsigned, const char *);
static void (*gUniform1i)(int, int); static void (*gGenTextures)(int, unsigned *);
static void (*gBindTexture)(unsigned, unsigned); static void (*gTexParameteri)(unsigned, unsigned, int);
static void (*gTexImage2D)(unsigned, int, int, int, int, int, unsigned, unsigned, const void *);
static void (*gVertexAttribPointer)(unsigned, int, unsigned, unsigned char, int, const void *);
static void (*gEnableVertexAttribArray)(unsigned); static void (*gDrawArrays)(unsigned, int, int);
static void (*gViewport)(int, int, int, int);
static P dpy, surf; static int uRot;
#define SYM(lib, v, n) if (!(*(void **)&v = dlsym(lib, n))) { fprintf(stderr, "face: no %s\n", n); return 0; }
static const char *VS =
	"attribute vec2 a; varying vec2 p;"
	"void main(){ p = vec2(a.x + 1.0, 1.0 - a.y) * 0.5; gl_Position = vec4(a, 0.0, 1.0); }";
// p: panel position (0..1, y down) -> l: picture position for the rotation
static const char *FS =
	"precision mediump float; varying vec2 p; uniform sampler2D t; uniform int r;"
	"void main(){ vec2 l = r == 90 ? vec2(1.0 - p.y, p.x) : r == 270 ? vec2(p.y, 1.0 - p.x) : p;"
	" gl_FragColor = texture2D(t, l); }";
static unsigned shader(unsigned kind, const char *src) {
	unsigned s = gCreateShader(kind); int ok = 0;
	gShaderSource(s, 1, &src, 0); gCompileShader(s); gGetShaderiv(s, 0x8B81, &ok);
	return ok ? s : 0;
}
static int gpu_open(void) {
	void *hwc = dlopen("libj2hwc.so", RTLD_NOW | RTLD_GLOBAL);
	void *egl = dlopen("libEGL.so.1", RTLD_NOW | RTLD_GLOBAL);
	void *gl = dlopen("libGLESv2.so.2", RTLD_NOW | RTLD_GLOBAL);
	if (!hwc || !egl || !gl) { fprintf(stderr, "face: %s\n", dlerror()); return 0; }
	P (*window)(void); SYM(hwc, window, "j2_hwc_window");
	SYM(egl, eGetDisplay, "eglGetDisplay"); SYM(egl, eInitialize, "eglInitialize");
	SYM(egl, eChooseConfig, "eglChooseConfig"); SYM(egl, eCreateWindowSurface, "eglCreateWindowSurface");
	SYM(egl, eCreateContext, "eglCreateContext"); SYM(egl, eMakeCurrent, "eglMakeCurrent");
	SYM(egl, eSwapBuffers, "eglSwapBuffers");
	SYM(gl, gCreateShader, "glCreateShader"); SYM(gl, gShaderSource, "glShaderSource");
	SYM(gl, gCompileShader, "glCompileShader"); SYM(gl, gCreateProgram, "glCreateProgram");
	SYM(gl, gAttachShader, "glAttachShader"); SYM(gl, gLinkProgram, "glLinkProgram");
	SYM(gl, gUseProgram, "glUseProgram"); SYM(gl, gGetShaderiv, "glGetShaderiv");
	SYM(gl, gGetProgramiv, "glGetProgramiv");
	SYM(gl, gGetAttribLocation, "glGetAttribLocation"); SYM(gl, gGetUniformLocation, "glGetUniformLocation");
	SYM(gl, gUniform1i, "glUniform1i"); SYM(gl, gGenTextures, "glGenTextures");
	SYM(gl, gBindTexture, "glBindTexture"); SYM(gl, gTexParameteri, "glTexParameteri");
	SYM(gl, gTexImage2D, "glTexImage2D"); SYM(gl, gVertexAttribPointer, "glVertexAttribPointer");
	SYM(gl, gEnableVertexAttribArray, "glEnableVertexAttribArray"); SYM(gl, gDrawArrays, "glDrawArrays");
	SYM(gl, gViewport, "glViewport");
	P win = window();
	if (!win) { fprintf(stderr, "face: no hwcomposer window\n"); return 0; }
	int maj, min, n = 0; P cfg;
	const int ca[] = { 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3033, 4, 0x3040, 4, 0x3038 };
	const int xa[] = { 0x3098, 2, 0x3038 };
	dpy = eGetDisplay(0);
	if (!dpy || !eInitialize(dpy, &maj, &min) || !eChooseConfig(dpy, ca, &cfg, 1, &n) || n < 1) return 0;
	surf = eCreateWindowSurface(dpy, cfg, win, 0);
	P ctx = eCreateContext(dpy, cfg, 0, xa);
	if (!surf || !ctx || !eMakeCurrent(dpy, surf, surf, ctx)) return 0;
	unsigned vs = shader(0x8B31, VS), fs = shader(0x8B30, FS), pr = gCreateProgram(), tex; int ok = 0;
	if (!vs || !fs) return 0;
	gAttachShader(pr, vs); gAttachShader(pr, fs); gLinkProgram(pr); gGetProgramiv(pr, 0x8B82, &ok);
	if (!ok) return 0;
	gUseProgram(pr);
	static const float quad[] = { -1, -1, 1, -1, -1, 1, 1, 1 };
	int a = gGetAttribLocation(pr, "a");
	gVertexAttribPointer(a, 2, 0x1406, 0, 0, quad); gEnableVertexAttribArray(a);
	gUniform1i(gGetUniformLocation(pr, "t"), 0); uRot = gGetUniformLocation(pr, "r");
	gGenTextures(1, &tex); gBindTexture(0x0DE1, tex);
	gTexParameteri(0x0DE1, 0x2801, 0x2601); gTexParameteri(0x0DE1, 0x2800, 0x2601);
	gTexParameteri(0x0DE1, 0x2802, 0x812F); gTexParameteri(0x0DE1, 0x2803, 0x812F);
	gViewport(0, 0, PW, PH);
	return 1;
}
static void gpu_show(void) {
	gTexImage2D(0x0DE1, 0, 0x1908, W, H, 0, 0x1908, 0x1401, canvas);
	gUniform1i(uRot, rot);
	for (int i = 0; i < 2; i++) { gDrawArrays(5, 0, 4); eSwapBuffers(dpy, surf); }  // both buffers
}

/* ---- CPU fallback: /dev/fb0 (RGBA, R at offset 0) ---- */
static int fd = -1; static char *mem; static struct fb_var_screeninfo v; static struct fb_fix_screeninfo f;
static int fb_open(void) {
	fd = open("/dev/fb0", O_RDWR);
	if (fd < 0 || ioctl(fd, FBIOGET_VSCREENINFO, &v) || ioctl(fd, FBIOGET_FSCREENINFO, &f) ||
	    v.xres != PW || v.yres != PH || v.bits_per_pixel != 32 || v.red.offset || v.green.offset != 8 ||
	    v.blue.offset != 16 || f.line_length < PW * 4) return 0;
	mem = mmap(NULL, f.smem_len, PROT_WRITE, MAP_SHARED, fd, 0);
	return mem != MAP_FAILED;
}
static int fb_show(void) {
	if (ioctl(fd, FBIOGET_VSCREENINFO, &v) || v.xoffset || PH > f.smem_len / f.line_length - v.yoffset) return 0;
	for (int y = 0; y < PH; y++) {
		uint32_t *row = (uint32_t *)(mem + (v.yoffset + y) * f.line_length);
		for (int x = 0; x < PW; x++)  // same mapping as the shader
			row[x] = rot == 90 ? canvas[x * W + (W - 1 - y)] : rot == 270 ? canvas[(H - 1 - x) * W + y] : canvas[y * W + x];
	}
	return 1;
}

int main(int argc, char **argv) {
	int test = argc > 1, gpu = 0;
	if (!test) {
		gpu = !getenv("DESKBOT_FORCE_SW") && gpu_open();
		if (!gpu && !fb_open()) return 1;
		fprintf(stderr, "face: renderer %s\n", gpu ? "GPU" : "CPU");
	}
	char s[128], last[128] = "";
	while (fgets(s, sizeof s, stdin)) {
		s[strcspn(s, "\n")] = 0;
		if (!strncmp(s, "@ROT ", 5)) {
			int r = atoi(s + 5);
			rot = r == 90 || r == 270 ? r : 0;
			W = rot ? PH : PW; H = rot ? PW : PH;
			strcpy(s, last);
		} else strcpy(last, s);
		draw(s);
		if (test) { fwrite(canvas, 4, W * H, stdout); continue; }
		if (gpu) gpu_show();
		else if (!fb_show()) return 3;
	}
	return 0;
}
