// The few functions of Signalsmith Stretch the comparison needs, as C.
#include "signalsmith-stretch.h"
typedef signalsmith::stretch::SignalsmithStretch<float> Stretch;
extern "C" {
Stretch *ss_new(float rate, long seed) { auto *s = new Stretch(seed); s->presetDefault(2, rate); return s; }
void ss_free(Stretch *s) { delete s; }
int ss_latency(Stretch *s, int output) { return output ? s->outputLatency() : s->inputLatency(); }
void ss_seek(Stretch *s, const float *const *in, int n, double rate) { s->seek(in, n, rate); }
void ss_process(Stretch *s, const float *const *in, int n, float *const *out, int m) { s->process(in, n, out, m); }
}
