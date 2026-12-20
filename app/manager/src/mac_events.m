#import <Foundation/Foundation.h>
#import <AppKit/AppKit.h>
#import <CoreBluetooth/CoreBluetooth.h>
#import <ServiceManagement/ServiceManagement.h>
#import <CoreAudio/CoreAudio.h>
#import <CoreAudio/AudioHardwareTapping.h>
#import <CoreAudio/CATapDescription.h>
#import <CoreGraphics/CoreGraphics.h>
#include <stdatomic.h>

int deskcat_bluetooth(void) {
    // Reading the class property does not construct a CBCentralManager.
    switch (CBManager.authorization) {
        case CBManagerAuthorizationDenied: return 1;
        case CBManagerAuthorizationRestricted: return 2;
        case CBManagerAuthorizationAllowedAlways: return 3;
        default: return 0;
    }
}

int deskcat_login(void) {
    if (@available(macOS 13.0, *)) {
        NSBundle *bundle = NSBundle.mainBundle;
        if (!bundle.bundleIdentifier || ![bundle.bundleURL.pathExtension isEqualToString:@"app"]) return 0;
        switch (SMAppService.mainAppService.status) {
            case SMAppServiceStatusNotRegistered: return 1;
            case SMAppServiceStatusEnabled: return 2;
            case SMAppServiceStatusRequiresApproval: return 3;
            default: return 0;
        }
    }
    return 0;
}

bool deskcat_set_login(bool on) {
    if (@available(macOS 13.0, *)) {
        int status = deskcat_login();
        if (!status) return false;
        if (on == (status != 1)) return true;
        SMAppService *service = SMAppService.mainAppService;
        return on ? [service registerAndReturnError:nil] : [service unregisterAndReturnError:nil];
    }
    return false;
}

static void open_settings(NSString *url) {
    [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:url]];
}

void deskcat_open_bluetooth(void) {
    open_settings(@"x-apple.systempreferences:com.apple.preference.security?Privacy_Bluetooth");
}

void deskcat_open_audio(void) {
    open_settings(@"x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture");
}

void deskcat_open_login(void) {
    if (@available(macOS 13.0, *)) [SMAppService openSystemSettingsLoginItems];
    else open_settings(@"x-apple.systempreferences:com.apple.preferences.users?LoginItems");
}

void deskcat_languages(void (*append)(void *, const char *), void *context) {
    @autoreleasepool {
        for (NSString *tag in NSLocale.preferredLanguages) append(context, tag.UTF8String);
    }
}

bool deskcat_activate_existing(void) {
    @autoreleasepool {
        NSString *identifier = NSBundle.mainBundle.bundleIdentifier;
        if (!identifier) return false;
        NSRunningApplication *current = NSRunningApplication.currentApplication;
        for (NSRunningApplication *app in [NSRunningApplication runningApplicationsWithBundleIdentifier:identifier]) {
            if (app.terminated || app.processIdentifier == current.processIdentifier) continue;
            NSComparisonResult order = [app.launchDate compare:current.launchDate];
            if (order == NSOrderedDescending || (order == NSOrderedSame && app.processIdentifier > current.processIdentifier)) continue;
            [app unhide];
            [app activateWithOptions:NSApplicationActivateAllWindows];
            return true;
        }
        return false;
    }
}

bool deskcat_is_visible(void) {
    if (NSApp.hidden) return false;
    for (NSWindow *window in NSApp.windows) {
        if (window.canBecomeMainWindow && window.visible && !window.miniaturized &&
            (window.occlusionState & NSWindowOcclusionStateVisible)) return true;
    }
    return false;
}

static AudioObjectID tap, aggregate;
static AudioDeviceIOProcID proc;
static atomic_uint peaks;
static float low, previous;
static atomic_bool receiving;
enum { BandCount=7 };
static atomic_uint bands[BandCount];
typedef struct { float b, a1, a2, s1, s2; } Bandpass;
static Bandpass filters[BandCount];

static void setup_bands(double rate) {
    const float centers[BandCount]={65,150,350,800,1800,4100,9200};
    for (int i=0;i<BandCount;i++) {
        float w=2*M_PI*fmin(centers[i]/rate,0.45);
        float alpha=sinf(w)/2.4f;
        filters[i]=(Bandpass){alpha/(1+alpha),-2*cosf(w)/(1+alpha),(1-alpha)/(1+alpha),0,0};
        atomic_store(&bands[i],0);
    }
}

void deskcat_bands(unsigned *values) {
    for(int i=0;i<BandCount;i++) values[i]=atomic_exchange(&bands[i],0);
}

static OSStatus analyze(AudioObjectID device, const AudioTimeStamp *now, const AudioBufferList *input,
                        const AudioTimeStamp *inputTime, AudioBufferList *output,
                        const AudioTimeStamp *outputTime, void *context) {
    if (!input || !input->mNumberBuffers) return noErr;
    const AudioBuffer *buffer = &input->mBuffers[0];
    const float *samples = buffer->mData;
    unsigned count = buffer->mDataByteSize / sizeof(float);
    if (!samples || !count) return noErr;
    atomic_store(&receiving,true);
    float energy = 0, bass = 0;
    float power[BandCount]={0};
    for (unsigned i = 0; i < count; ++i) {
        float x = samples[i];
        for (int j=0;j<BandCount;j++) {
            Bandpass *f=&filters[j];
            float y=f->b*x+f->s1;
            f->s1=f->s2-f->a1*y;
            f->s2=-f->b*x-f->a2*y;
            power[j]+=y*y;
        }
        low += 0.019f * (x - low);
        energy += x*x;
        bass += low*low;
    }
    float level = sqrtf(energy/count), bottom = sqrtf(bass/count);
    for (int j=0;j<BandCount;j++) {
        unsigned v=fminf(1000,sqrtf(power[j]/count)*(3500+j*700));
        unsigned prev=atomic_load(&bands[j]);
        while(prev<v && !atomic_compare_exchange_weak(&bands[j],&prev,v)) {}
    }
    float attack = fmaxf(0, bottom - previous);
    previous += (bottom - previous)*0.12f;
    unsigned volume = fminf(1000, level * 3000);
    unsigned beat = fminf(1000, attack * 8500);
    unsigned old = atomic_load(&peaks), next;
    do {
        next = (MAX(old >> 16,volume) << 16) | MAX(old & 65535,beat);
    } while (!atomic_compare_exchange_weak(&peaks,&old,next));
    return noErr;
}

unsigned deskcat_levels(void) { return atomic_exchange(&peaks,0); }
#ifdef DESKCAT_TEST
int main(void) {
    setup_bands(48000);
    unsigned levels[BandCount];
    float data[960] = {0};
    AudioBufferList input = { .mNumberBuffers=1, .mBuffers={{1,sizeof(data),data}} };
    analyze(0,NULL,&input,NULL,NULL,NULL,NULL);
    if (deskcat_levels()!=0) return 1;
    for (int i=0;i<960;i++) data[i]=0.3f*sinf(2*M_PI*80*i/48000);
    analyze(0,NULL,&input,NULL,NULL,NULL,NULL);
    unsigned bass=deskcat_levels();
    deskcat_bands(levels);
    if(levels[0]<=levels[5])return 2;
    for (int i=0;i<960;i++) data[i]=0.3f*sinf(2*M_PI*4000*i/48000);
    analyze(0,NULL,&input,NULL,NULL,NULL,NULL);
    unsigned treble=deskcat_levels();
    deskcat_bands(levels);
    if(levels[5]<=levels[0])return 3;
    printf("80Hz: %u/%u, 4kHz: %u/%u\n",bass>>16,bass&65535,treble>>16,treble&65535);
    return (bass>>16)<500 || (bass&65535)<=(treble&65535) || deskcat_levels()!=0;
}
#endif
bool deskcat_receiving(void) {return atomic_exchange(&receiving,false);}

void deskcat_stop(void) {
    if (proc) {
        AudioDeviceStop(aggregate,proc);
        AudioDeviceDestroyIOProcID(aggregate,proc);
        proc = NULL;
    }
    if (aggregate) AudioHardwareDestroyAggregateDevice(aggregate);
    if (@available(macOS 14.2,*)) {
        if (tap) AudioHardwareDestroyProcessTap(tap);
    }
    aggregate = tap = 0;
    previous = low = 0;
    atomic_store(&peaks,0);
    atomic_store(&receiving,false);
}

int deskcat_start(void) {
    if (@available(macOS 14.2,*)) {
        @autoreleasepool {
            CATapDescription *desc = [[CATapDescription alloc] initMonoGlobalTapButExcludeProcesses:@[]];
            desc.privateTap = YES;
            desc.name = @"DeskCat";
            OSStatus status = AudioHardwareCreateProcessTap(desc,&tap);
            if (status) {deskcat_stop();return status;}
            AudioObjectPropertyAddress address = { kAudioTapPropertyFormat, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain };
            AudioStreamBasicDescription format = {0};
            UInt32 bytes = sizeof(format);
            status = AudioObjectGetPropertyData(tap,&address,0,NULL,&bytes,&format);
            if (status || format.mFormatID != kAudioFormatLinearPCM || !(format.mFormatFlags & kAudioFormatFlagIsFloat) || format.mBitsPerChannel != 32) {
                deskcat_stop();return status ?: -2;
            }
            setup_bands(format.mSampleRate);
            NSDictionary *config = @{
                @kAudioAggregateDeviceNameKey: @"DeskCat",
                @kAudioAggregateDeviceUIDKey: [NSUUID UUID].UUIDString,
                @kAudioAggregateDeviceIsPrivateKey: @YES,
                @kAudioAggregateDeviceTapAutoStartKey: @YES,
                @kAudioAggregateDeviceTapListKey: @[@{@kAudioSubTapUIDKey: desc.UUID.UUIDString}]
            };
            status = AudioHardwareCreateAggregateDevice((__bridge CFDictionaryRef)config,&aggregate);
            if (!status) status = AudioDeviceCreateIOProcID(aggregate,analyze,NULL,&proc);
            if (!status) status = AudioDeviceStart(aggregate,proc);
            if (status) deskcat_stop();
            return status;
        }
    }
    return -1;
}

static atomic_bool locked;
void deskcat_watch_lock(void) {
    NSDictionary *session = CFBridgingRelease(CGSessionCopyCurrentDictionary());
    atomic_store(&locked,[session[@"CGSSessionScreenIsLocked"] boolValue]);
    NSDistributedNotificationCenter *center = [NSDistributedNotificationCenter defaultCenter];
    for (NSString *name in @[@"com.apple.screenIsLocked", @"com.apple.screenIsUnlocked"]) {
        [center addObserverForName:name object:nil queue:nil usingBlock:^(NSNotification *note) {
            atomic_store(&locked,[note.name isEqualToString:@"com.apple.screenIsLocked"]);
        }];
    }
}
bool deskcat_locked(void) {return atomic_load(&locked);}
