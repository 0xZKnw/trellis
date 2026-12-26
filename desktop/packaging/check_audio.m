// Do not link Speech or AVFoundation. Import their declarations before mapping
// all permission, recording and recognition classes to these local doubles.
#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <Speech/Speech.h>
#import <WebKit/WebKit.h>
#import <PDFKit/PDFKit.h>
#import <UserNotifications/UserNotifications.h>
#import <Vision/Vision.h>
#include <assert.h>

typedef SFSpeechRecognizerAuthorizationStatus SpeechStatus;
static SpeechStatus speech;
static AVAuthorizationStatus microphone;
static unsigned speechPrompts, micPrompts, engines, started, taps, stopped, cancelled, requests;
static BOOL local, available, bundled;
static void (^speechResponse)(SpeechStatus);
static void (^micResponse)(BOOL);

static NSTimeInterval now;
@interface AudioClock : NSObject
@end
@implementation AudioClock
+ (AudioClock *)processInfo { return [self new]; }
- (NSTimeInterval)systemUptime { return now; }
@end

@interface AudioBundle : NSObject
@end
@implementation AudioBundle
+ (id)mainBundle { return [self new]; }
- (NSString *)bundleIdentifier { return bundled ? @"org.trellis.test.audio" : nil; }
@end

@interface AudioCapture : NSObject
@end
@implementation AudioCapture
+ (AVAuthorizationStatus)authorizationStatusForMediaType:(NSString *)type {
    assert([type isEqualToString:@"fake-audio"]);
    return microphone;
}
+ (void)requestAccessForMediaType:(NSString *)type completionHandler:(void (^)(BOOL))answer {
    assert([type isEqualToString:@"fake-audio"] && !micResponse);
    micPrompts++;
    micResponse = answer;
}
@end

@interface AudioRequest : NSObject
@property BOOL shouldReportPartialResults;
@property BOOL requiresOnDeviceRecognition;
@property NSURL *url;
@end
@implementation AudioRequest
- (id)initWithURL:(NSURL *)url { if ((self = [super init])) _url = url; return self; }
- (void)appendAudioPCMBuffer:(AVAudioPCMBuffer *)buffer { (void)buffer; }
- (void)endAudio {}
@end

@interface AudioTask : NSObject
@end
@implementation AudioTask
- (void)cancel { cancelled++; }
@end

@interface AudioResult : NSObject
@property BOOL isFinal;
@property NSString *formattedString;
@end
@implementation AudioResult
- (AudioResult *)bestTranscription { return self; }
@end

typedef void (^AudioHandler)(AudioResult *, NSError *);
static AudioHandler recognition;
@interface AudioRecognizer : NSObject
@property NSOperationQueue *queue;
@end
@implementation AudioRecognizer
+ (SpeechStatus)authorizationStatus { return speech; }
+ (void)requestAuthorization:(void (^)(SpeechStatus))answer {
    assert(!speechResponse);
    speechPrompts++;
    speechResponse = answer;
}
- (id)initWithLocale:(NSLocale *)locale { assert(locale); return [super init]; }
- (BOOL)isAvailable { return available; }
- (BOOL)supportsOnDeviceRecognition { return local; }
- (AudioTask *)recognitionTaskWithRequest:(AudioRequest *)request resultHandler:(AudioHandler)handler {
    assert(speech == SFSpeechRecognizerAuthorizationStatusAuthorized);
    assert(request.requiresOnDeviceRecognition && local);
    requests++;
    recognition = handler;
    return [AudioTask new];
}
@end

@interface AudioInput : NSObject
@end
@implementation AudioInput
- (double)sampleRate { return 16000; }
- (unsigned)channelCount { return 1; }
- (AudioInput *)outputFormatForBus:(unsigned)bus { assert(!bus); return self; }
- (void)installTapOnBus:(unsigned)bus bufferSize:(unsigned)size format:(AudioInput *)format
                   block:(void (^)(AVAudioPCMBuffer *, AVAudioTime *))block {
    assert(!bus && size && format && block && !taps);
    taps++;
}
- (BOOL)installTapOnBus:(unsigned)bus bufferSize:(unsigned)size format:(AudioInput *)format
                   error:(NSError **)error block:(AVAudioNodeTapBlock)block {
    (void)error;
    [self installTapOnBus:bus bufferSize:size format:format block:block];
    return YES;
}
- (void)removeTapOnBus:(unsigned)bus { assert(!bus && taps == 1); taps--; }
@end

@interface AudioEngineDouble : NSObject
@property AudioInput *inputNode;
@end
@implementation AudioEngineDouble
- (id)init {
    if ((self = [super init])) {
        engines++;
        assert(microphone == AVAuthorizationStatusAuthorized);
        _inputNode = [AudioInput new];
    }
    return self;
}
- (void)prepare {}
- (BOOL)startAndReturnError:(NSError **)error { (void)error; started++; return YES; }
- (void)stop { stopped++; }
@end

#define NSBundle AudioBundle
#define NSProcessInfo AudioClock
#define AVCaptureDevice AudioCapture
#define AVMediaTypeAudio @"fake-audio"
#define AVAudioEngine AudioEngineDouble
#define AVAudioInputNode AudioInput
#define AVAudioFormat AudioInput
#define SFSpeechRecognizer AudioRecognizer
#define SFSpeechAudioBufferRecognitionRequest AudioRequest
#define SFSpeechURLRecognitionRequest AudioRequest
#define SFSpeechRecognitionTask AudioTask
#define SFSpeechRecognitionResult AudioResult
#import "../app/macos/preview_mac.m"
void *blood_mac_nswindow(uint64_t host) { (void)host; return NULL; }

static void pump(void) {
    __block BOOL done = NO;
    dispatch_async(dispatch_get_main_queue(), ^{ done = YES; });
    while (!done) {
        [[NSRunLoop mainRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:.001]];
    }
}

static void reset(void) {
    trellis_mac_dictation_stop();
    assert(!taps && !speechResponse && !micResponse);
    speech = SFSpeechRecognizerAuthorizationStatusAuthorized;
    microphone = AVAuthorizationStatusAuthorized;
    speechPrompts = micPrompts = engines = started = stopped = cancelled = requests = 0;
    local = available = bundled = YES;
    recognition = nil;
}

static void answerSpeech(SpeechStatus reply) {
    assert(speechResponse);
    speech = reply;
    speechResponse(reply);
    speechResponse = nil;
    pump();
}

static void answerMic(BOOL yes) {
    assert(micResponse);
    microphone = yes ? AVAuthorizationStatusAuthorized : AVAuthorizationStatusDenied;
    micResponse(yes);
    micResponse = nil;
    pump();
}

static void finish(AudioHandler handler, NSString *text) {
    AudioResult *result = [AudioResult new];
    result.formattedString = text;
    result.isFinal = YES;
    handler(result, nil);
    pump();
}

static void dictation(void) {
    SpeechStatus speechCases[] = {SFSpeechRecognizerAuthorizationStatusAuthorized,
        SFSpeechRecognizerAuthorizationStatusNotDetermined, SFSpeechRecognizerAuthorizationStatusDenied,
        SFSpeechRecognizerAuthorizationStatusRestricted};
    AVAuthorizationStatus micCases[] = {AVAuthorizationStatusAuthorized, AVAuthorizationStatusNotDetermined,
        AVAuthorizationStatusDenied, AVAuthorizationStatusRestricted};
    for (unsigned i = 0; i < 4; i++) {
        for (unsigned j = 0; j < 4; j++) {
            reset();
            speech = speechCases[i];
            microphone = micCases[j];
            int state = trellis_mac_dictation_start(NULL, 0);
            if (i > 1 || j > 1) {
                assert(state == -1 && !speechPrompts && !micPrompts && !engines);
            } else if (i || j) {
                assert(state == 2 && !engines && (speechPrompts + micPrompts == 1));
                trellis_mac_dictation_stop();
                if (speechPrompts) answerSpeech(SFSpeechRecognizerAuthorizationStatusAuthorized);
                else answerMic(YES);
                assert(trellis_mac_dictation_state() == 0 && !engines);
            } else {
                assert(state == 1 && engines == 1 && !speechPrompts && !micPrompts);
                microphone = AVAuthorizationStatusDenied;
                assert(trellis_mac_dictation_state() == -1 && stopped == 1 && !taps);
            }
        }
    }
    reset();
    local = NO;
    assert(trellis_mac_dictation_start(NULL, 0) == -1 && !engines);
    for (unsigned choice = 0; choice < 4; choice++) {
        reset();
        speech = SFSpeechRecognizerAuthorizationStatusNotDetermined;
        microphone = AVAuthorizationStatusNotDetermined;
        assert(trellis_mac_dictation_start(NULL, 0) == 2);
        assert(trellis_mac_dictation_state() == 2 && speechPrompts == 1 && !micPrompts && !engines);
        if (choice == 0) {
            answerSpeech(SFSpeechRecognizerAuthorizationStatusDenied);
            assert(trellis_mac_dictation_state() == -1 && !micPrompts && !engines);
            continue;
        }
        answerSpeech(SFSpeechRecognizerAuthorizationStatusAuthorized);
        assert(trellis_mac_dictation_state() == 2 && micPrompts == 1 && !engines);
        if (choice == 1) trellis_mac_dictation_stop();
        answerMic(choice != 2);
        if (choice < 3) {
            assert(trellis_mac_dictation_state() == (choice == 1 ? 0 : -1));
            assert(!engines && !taps && !requests);
            continue;
        }
        assert(trellis_mac_dictation_state() == 1 && taps && started == 1 && requests == 1);
        AudioHandler old = recognition;
        trellis_mac_dictation_stop();
        assert(!taps && stopped == 1 && cancelled == 1);
        assert(trellis_mac_dictation_start(NULL, 0) == 1);
        finish(old, @"outdated");
        assert(trellis_mac_dictation_state() == 1 && taps);
        uint8_t bytes[64] = {0};
        assert(!trellis_mac_dictation_copy_text(bytes, sizeof(bytes)));
        finish(recognition, @"bonjour");
        assert(!trellis_mac_dictation_state() && !taps);
        assert(trellis_mac_dictation_copy_text(bytes, sizeof(bytes)) == 7 && !memcmp(bytes, "bonjour", 7));
    }
}

static int transcribe(NSString *file, NSString *out) {
    return trellis_mac_audio_transcribe((const uint8_t *)file.UTF8String, strlen(file.UTF8String),
        NULL, 0, (const uint8_t *)out.UTF8String, strlen(out.UTF8String));
}

static void transcription(void) {
    NSFileManager *fm = [NSFileManager defaultManager];
    NSString *root = [NSTemporaryDirectory() stringByAppendingPathComponent:NSUUID.UUID.UUIDString];
    assert([fm createDirectoryAtPath:root withIntermediateDirectories:NO attributes:nil error:nil]);
    NSString *file = [root stringByAppendingPathComponent:@"fixture.wav"];
    NSString *out = [root stringByAppendingPathComponent:@"text"];
    assert([@"fixture" writeToFile:file atomically:YES encoding:NSUTF8StringEncoding error:nil]);
    reset();
    speech = SFSpeechRecognizerAuthorizationStatusDenied;
    assert(transcribe(file, out) == -1 && !speechPrompts && !requests);
    reset();
    available = NO;
    assert(transcribe(file, out) == -1 && !requests);
    reset();
    local = NO;
    assert(transcribe(file, out) == -1 && !requests);
    for (unsigned granted = 0; granted < 2; granted++) {
        reset();
        speech = SFSpeechRecognizerAuthorizationStatusNotDetermined;
        microphone = AVAuthorizationStatusDenied;
        assert(transcribe(file, out) == -5);
        assert(transcribe(file, out) == -5 && speechPrompts == 1 && !requests);
        answerSpeech(granted ? SFSpeechRecognizerAuthorizationStatusAuthorized : SFSpeechRecognizerAuthorizationStatusDenied);
        if (!granted) {
            assert(transcribe(file, out) == -1 && !requests && ![fm fileExistsAtPath:out]);
            continue;
        }
        assert(transcribe(file, out) == -6);
        assert(transcribe(file, out) == -6 && requests == 1 && !micPrompts && !engines);
        finish(recognition, @"merci");
        assert(transcribe(file, out) == 5 && requests == 1);
        assert([[NSString stringWithContentsOfFile:out encoding:NSUTF8StringEncoding error:nil] isEqualToString:@"merci"]);
    }
    reset();
    assert(transcribe(file, out) == -6);
    now += 31;
    assert(transcribe(file, out) == -3 && cancelled == 1);
    assert(transcribe(file, out) == -6);
    AudioHandler old = recognition;
    assert(trellis_mac_audio_transcribe(NULL, 0, NULL, 0, NULL, 0) == 0 && cancelled == 2);
    assert(transcribe(file, out) == -6);
    finish(old, @"stale");
    assert(transcribe(file, out) == -6);
    speech = SFSpeechRecognizerAuthorizationStatusRestricted;
    assert(transcribe(file, out) == -1 && cancelled == 3);
    assert([fm removeItemAtPath:root error:nil]);
}

int main(void) {
    @autoreleasepool {
        dictation();
        transcription();
        reset();
        bundled = NO;
        assert(trellis_mac_dictation_start(NULL, 0) == -1 && !speechPrompts && !micPrompts && !engines);
        puts("Audio permission checks passed with local doubles");
    }
}
