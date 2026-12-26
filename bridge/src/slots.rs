//! Compares the numbers that Blood calls WebView2 with, and the names of what it
//! hears, with Microsoft's own definitions.

use web_core::Interface;
use webview2_com::Microsoft::Web::WebView2::Win32::*;

#[test]
fn blood_calls_the_right_functions() {
    let source = include_str!("../../apps/motor/orders.blood");
    macro_rules! places { ($($name:literal $of:ident $what:ident),* $(,)?) => { [$(($name, std::mem::offset_of!($of, $what) / 8)),*] } }
    let places = places![
        "PAGE_SOURCE" ICoreWebView2_Vtbl Source,
        "PAGE_SCRIPT" ICoreWebView2_Vtbl ExecuteScript,
        "PAGE_RELOAD" ICoreWebView2_Vtbl Reload,
        "PAGE_CAN_BACK" ICoreWebView2_Vtbl CanGoBack,
        "PAGE_CAN_AHEAD" ICoreWebView2_Vtbl CanGoForward,
        "PAGE_BACK" ICoreWebView2_Vtbl GoBack,
        "PAGE_AHEAD" ICoreWebView2_Vtbl GoForward,
        "PAGE_STOP" ICoreWebView2_Vtbl Stop,
        "PAGE_TITLE" ICoreWebView2_Vtbl DocumentTitle,
        "PAGE_TOOLS" ICoreWebView2_Vtbl OpenDevToolsWindow,
        "FRAME_DRAWN" ICoreWebView2Controller_Vtbl SetIsVisible,
        "FRAME_ZOOM" ICoreWebView2Controller_Vtbl ZoomFactor,
        "FRAME_ZOOM_TO" ICoreWebView2Controller_Vtbl SetZoomFactor,
        "FRAME_KEYS" ICoreWebView2Controller_Vtbl MoveFocus,
        "FRAME_MOVED" ICoreWebView2Controller_Vtbl NotifyParentWindowPositionChanged,
        "PAGE2_HOME" ICoreWebView2_2_Vtbl Environment,
        "PAGE6_TASKS" ICoreWebView2_6_Vtbl OpenTaskManagerWindow,
        "PAGE8_MUTE" ICoreWebView2_8_Vtbl SetIsMuted,
        "PAGE8_SOUNDS" ICoreWebView2_8_Vtbl IsDocumentPlayingAudio,
        "PAGE16_PRINT" ICoreWebView2_16_Vtbl ShowPrintUI,
        "PAGE19_LEVEL" ICoreWebView2_19_Vtbl SetMemoryUsageTargetLevel,
        "HOME8_PROGRAMS" ICoreWebView2Environment8_Vtbl GetProcessInfos,
        "LIST_COUNT" ICoreWebView2ProcessInfoCollection_Vtbl Count,
        "LIST_ONE" ICoreWebView2ProcessInfoCollection_Vtbl GetValueAtIndex,
        "PROGRAM_ID" ICoreWebView2ProcessInfo_Vtbl ProcessId,
        "PROGRAM_KIND" ICoreWebView2ProcessInfo_Vtbl Kind,
        "PAGE_PROCESS" ICoreWebView2_Vtbl BrowserProcessId,
        "PROFILE7_ADD" ICoreWebView2Profile7_Vtbl AddBrowserExtension,
        "PROFILE7_LIST" ICoreWebView2Profile7_Vtbl GetBrowserExtensions,
        "LIST_COUNT" ICoreWebView2BrowserExtensionList_Vtbl Count,
        "LIST_ONE" ICoreWebView2BrowserExtensionList_Vtbl GetValueAtIndex,
        "EXTENSION_ID" ICoreWebView2BrowserExtension_Vtbl Id,
        "EXTENSION_NAME" ICoreWebView2BrowserExtension_Vtbl Name,
        "EXTENSION_OUT" ICoreWebView2BrowserExtension_Vtbl Remove,
        "EXTENSION_IS_ON" ICoreWebView2BrowserExtension_Vtbl IsEnabled,
        "EXTENSION_TURN" ICoreWebView2BrowserExtension_Vtbl Enable,
        "LOAD_ON_BYTES" ICoreWebView2DownloadOperation_Vtbl add_BytesReceivedChanged,
        "LOAD_ON_STATE" ICoreWebView2DownloadOperation_Vtbl add_StateChanged,
        "LOAD_ADDRESS" ICoreWebView2DownloadOperation_Vtbl Uri,
        "LOAD_TOTAL" ICoreWebView2DownloadOperation_Vtbl TotalBytesToReceive,
        "LOAD_BYTES" ICoreWebView2DownloadOperation_Vtbl BytesReceived,
        "LOAD_PATH" ICoreWebView2DownloadOperation_Vtbl ResultFilePath,
        "LOAD_STATE" ICoreWebView2DownloadOperation_Vtbl State,
        "LOAD_WHY" ICoreWebView2DownloadOperation_Vtbl InterruptReason,
        "LOAD_CANCEL" ICoreWebView2DownloadOperation_Vtbl Cancel,
        "LOAD_PAUSE" ICoreWebView2DownloadOperation_Vtbl Pause,
        "LOAD_RESUME" ICoreWebView2DownloadOperation_Vtbl Resume,
        "PAGE_SETTINGS" ICoreWebView2_Vtbl Settings,
        "PAGE_GO" ICoreWebView2_Vtbl Navigate,
        "PAGE_ON_START" ICoreWebView2_Vtbl add_NavigationStarting,
        "PAGE_ON_CONTENT" ICoreWebView2_Vtbl add_ContentLoading,
        "PAGE_ON_END" ICoreWebView2_Vtbl add_NavigationCompleted,
        "PAGE_ON_FAIL" ICoreWebView2_Vtbl add_ProcessFailed,
        "PAGE_KEEP_SCRIPT" ICoreWebView2_Vtbl AddScriptToExecuteOnDocumentCreated,
        "PAGE_ON_WORD" ICoreWebView2_Vtbl add_WebMessageReceived,
        "PAGE_ON_WINDOW" ICoreWebView2_Vtbl add_NewWindowRequested,
        "PAGE_ON_FULL" ICoreWebView2_Vtbl add_ContainsFullScreenElementChanged,
        "PAGE_IS_FULL" ICoreWebView2_Vtbl ContainsFullScreenElement,
        "PAGE_ON_CLOSE" ICoreWebView2_Vtbl add_WindowCloseRequested,
        "PAGE3_SLEEP" ICoreWebView2_3_Vtbl TrySuspend,
        "PAGE4_ON_DOWNLOAD" ICoreWebView2_4_Vtbl add_DownloadStarting,
        "PAGE8_ON_SOUND" ICoreWebView2_8_Vtbl add_IsDocumentPlayingAudioChanged,
        "PAGE13_PROFILE" ICoreWebView2_13_Vtbl Profile,
        "PAGE25_SAVE" ICoreWebView2_25_Vtbl ShowSaveAsUI,
        "PAGE28_FIND" ICoreWebView2_28_Vtbl Find,
        "PROFILE_COLORS" ICoreWebView2Profile_Vtbl SetPreferredColorScheme,
        "PROFILE2_CLEAR" ICoreWebView2Profile2_Vtbl ClearBrowsingData,
        "SET_SCRIPT" ICoreWebView2Settings_Vtbl SetIsScriptEnabled,
        "SET_STATUS" ICoreWebView2Settings_Vtbl SetIsStatusBarEnabled,
        "SET_TOOLS" ICoreWebView2Settings_Vtbl SetAreDevToolsEnabled,
        "SET_MENUS" ICoreWebView2Settings_Vtbl SetAreDefaultContextMenusEnabled,
        "SET_ZOOM" ICoreWebView2Settings_Vtbl SetIsZoomControlEnabled,
        "SET4_PASSWORDS" ICoreWebView2Settings4_Vtbl SetIsPasswordAutosaveEnabled,
        "SET4_FILL" ICoreWebView2Settings4_Vtbl SetIsGeneralAutofillEnabled,
        "SET5_PINCH" ICoreWebView2Settings5_Vtbl SetIsPinchZoomEnabled,
        "SET6_SWIPE" ICoreWebView2Settings6_Vtbl SetIsSwipeNavigationEnabled,
        "SET9_REGIONS" ICoreWebView2Settings9_Vtbl SetIsNonClientRegionSupportEnabled,
        "HOME10_OPTIONS" ICoreWebView2Environment10_Vtbl CreateCoreWebView2ControllerOptions,
        "HOME10_FRAME" ICoreWebView2Environment10_Vtbl CreateCoreWebView2ControllerWithOptions,
        "HOME15_FIND" ICoreWebView2Environment15_Vtbl CreateFindOptions,
        "FIND_TERM" ICoreWebView2FindOptions_Vtbl SetFindTerm,
        "FIND_START" ICoreWebView2Find_Vtbl Start,
        "OPTION_PRIVATE" ICoreWebView2ControllerOptions_Vtbl SetIsInPrivateModeEnabled,
        "OPTION3_COLOR" ICoreWebView2ControllerOptions3_Vtbl SetDefaultBackgroundColor,
        "FRAME_PAGE" ICoreWebView2Controller_Vtbl CoreWebView2,
        "FRAME_PLACE" ICoreWebView2Controller_Vtbl SetBounds,
        "FRAME_CLOSE" ICoreWebView2Controller_Vtbl Close,
        "FRAME_ON_KEY" ICoreWebView2Controller_Vtbl add_AcceleratorKeyPressed,
        "FRAME2_COLOR" ICoreWebView2Controller2_Vtbl SetDefaultBackgroundColor,
        "START_ADDRESS" ICoreWebView2NavigationStartingEventArgs_Vtbl Uri,
        "START_CLICKED" ICoreWebView2NavigationStartingEventArgs_Vtbl IsUserInitiated,
        "START_NUMBER" ICoreWebView2NavigationStartingEventArgs_Vtbl NavigationId,
        "START_CANCEL" ICoreWebView2NavigationStartingEventArgs_Vtbl SetCancel,
        "START3_KIND" ICoreWebView2NavigationStartingEventArgs3_Vtbl NavigationKind,
        "END_FINE" ICoreWebView2NavigationCompletedEventArgs_Vtbl IsSuccess,
        "END_ERROR" ICoreWebView2NavigationCompletedEventArgs_Vtbl WebErrorStatus,
        "FAIL_KIND" ICoreWebView2ProcessFailedEventArgs_Vtbl ProcessFailedKind,
        "DOWNLOAD_HOW" ICoreWebView2DownloadStartingEventArgs_Vtbl DownloadOperation,
        "DOWNLOAD_TAKEN" ICoreWebView2DownloadStartingEventArgs_Vtbl SetHandled,
        "WINDOW_ADDRESS" ICoreWebView2NewWindowRequestedEventArgs_Vtbl Uri,
        "WINDOW_PAGE" ICoreWebView2NewWindowRequestedEventArgs_Vtbl SetNewWindow,
        "WINDOW_TAKEN" ICoreWebView2NewWindowRequestedEventArgs_Vtbl SetHandled,
        "WINDOW_CLICKED" ICoreWebView2NewWindowRequestedEventArgs_Vtbl IsUserInitiated,
        "WINDOW_LATER" ICoreWebView2NewWindowRequestedEventArgs_Vtbl GetDeferral,
        "LATER_DONE" ICoreWebView2Deferral_Vtbl Complete,
        "KEY_KIND" ICoreWebView2AcceleratorKeyPressedEventArgs_Vtbl KeyEventKind,
        "KEY_CODE" ICoreWebView2AcceleratorKeyPressedEventArgs_Vtbl VirtualKey,
        "KEY_TAKEN" ICoreWebView2AcceleratorKeyPressedEventArgs_Vtbl SetHandled,
        "WORD_TEXT" ICoreWebView2WebMessageReceivedEventArgs_Vtbl TryGetWebMessageAsString,
    ];
    for (name, place) in places {
        assert!(source.contains(&format!("const {name}: u32 = {place}\n")), "{name} = {place}");
    }
    for (name, value) in [("LOAD_CUT", COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED.0), ("LOAD_COMPLETE", COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED.0), ("LOAD_USER_PAUSED", COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED.0)] {
        assert!(source.contains(&format!("const {name}: u32 = {value}\n")), "{name} = {value}");
    }
    let faces = [(127, ICoreWebView2Profile7::IID), (2, ICoreWebView2_2::IID), (6, ICoreWebView2_6::IID), (8, ICoreWebView2_8::IID), (16, ICoreWebView2_16::IID), (19, ICoreWebView2_19::IID), (108, ICoreWebView2Environment8::IID),
        (3, ICoreWebView2_3::IID), (4, ICoreWebView2_4::IID), (13, ICoreWebView2_13::IID), (25, ICoreWebView2_25::IID), (28, ICoreWebView2_28::IID), (110, ICoreWebView2Environment10::IID), (115, ICoreWebView2Environment15::IID), (122, ICoreWebView2Profile2::IID), (134, ICoreWebView2Settings4::IID), (135, ICoreWebView2Settings5::IID), (136, ICoreWebView2Settings6::IID), (139, ICoreWebView2Settings9::IID), (143, ICoreWebView2ControllerOptions3::IID), (152, ICoreWebView2Controller2::IID), (163, ICoreWebView2NavigationStartingEventArgs3::IID)];
    for (which, id) in faces {
        let n: [u32; 4] = unsafe { std::mem::transmute(id) };
        let line = format!("        {which} => [0x{:08X}, 0x{:08X}, 0x{:08X}, 0x{:08X}]\n", n[0], n[1], n[2], n[3]);
        assert!(source.contains(&line), "{line}");
    }
}

#[test]
fn blood_hears_under_the_right_names() {
    let source = include_str!("../../apps/motor/heard.blood");
    let halves = |id: web_core::GUID| -> String {
        let n: [u64; 2] = unsafe { std::mem::transmute(id) };
        format!("[0x{:016X}, 0x{:016X}]\n", n[0], n[1])
    };
    let kinds = [
        ("ON_HOME_MADE", ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler::IID),
        ("ON_FRAME_MADE", ICoreWebView2CreateCoreWebView2ControllerCompletedHandler::IID),
        ("ON_SCRIPT_KEPT", ICoreWebView2AddScriptToExecuteOnDocumentCreatedCompletedHandler::IID),
        ("ON_KEY", ICoreWebView2AcceleratorKeyPressedEventHandler::IID),
        ("ON_FULL", ICoreWebView2ContainsFullScreenElementChangedEventHandler::IID),
        ("ON_CONTENT", ICoreWebView2ContentLoadingEventHandler::IID),
        ("ON_STARTS", ICoreWebView2NavigationStartingEventHandler::IID),
        ("ON_ENDS", ICoreWebView2NavigationCompletedEventHandler::IID),
        ("ON_FAILS", ICoreWebView2ProcessFailedEventHandler::IID),
        ("ON_DOWNLOAD", ICoreWebView2DownloadStartingEventHandler::IID),
        ("ON_SOUND", ICoreWebView2IsDocumentPlayingAudioChangedEventHandler::IID),
        ("ON_WINDOW", ICoreWebView2NewWindowRequestedEventHandler::IID),
        ("ON_WORD", ICoreWebView2WebMessageReceivedEventHandler::IID),
        ("ON_CLOSES", ICoreWebView2WindowCloseRequestedEventHandler::IID),
        ("ON_SAID", ICoreWebView2ExecuteScriptCompletedHandler::IID),
        ("ON_SLEPT", ICoreWebView2TrySuspendCompletedHandler::IID),
        ("ON_FOUND", ICoreWebView2FindStartCompletedHandler::IID),
        ("ON_SAVED", ICoreWebView2ShowSaveAsUICompletedHandler::IID),
        ("ON_CLEARED", ICoreWebView2ClearBrowsingDataCompletedHandler::IID),
        ("ON_BYTES", ICoreWebView2BytesReceivedChangedEventHandler::IID),
        ("ON_STATE", ICoreWebView2StateChangedEventHandler::IID),
        ("ON_LIST", ICoreWebView2ProfileGetBrowserExtensionsCompletedHandler::IID),
        ("ON_OUT", ICoreWebView2BrowserExtensionRemoveCompletedHandler::IID),
        ("ON_TURNED", ICoreWebView2BrowserExtensionEnableCompletedHandler::IID),
        ("ON_IN", ICoreWebView2ProfileAddBrowserExtensionCompletedHandler::IID),
    ];
    for (i, (name, id)) in kinds.into_iter().enumerate() {
        assert!(source.contains(&format!("const {name}: u64 = {}\n", i + 1)), "{name}");
        assert!(source.contains(&format!("        {} => {}", i + 1, halves(id))), "{name}");
    }
    assert!(source.contains(&format!("        30 => {}", halves(ICoreWebView2EnvironmentOptions::IID))));
    assert!(source.contains(&format!("MORE_OPTIONS: Vec<u64> = {}", halves(ICoreWebView2EnvironmentOptions6::IID))));
    let version = unsafe { CORE_WEBVIEW_TARGET_PRODUCT_VERSION.to_string() }.unwrap();
    assert!(source.contains(&format!("WRITTEN_FOR: str = \"{version}\"")));
    // The tables have the functions in Microsoft's order.
    assert_eq!(std::mem::offset_of!(ICoreWebView2EnvironmentOptions_Vtbl, Language) / 8, 5);
    assert_eq!(std::mem::offset_of!(ICoreWebView2EnvironmentOptions_Vtbl, TargetCompatibleBrowserVersion) / 8, 7);
    assert_eq!(std::mem::offset_of!(ICoreWebView2EnvironmentOptions_Vtbl, AllowSingleSignOnUsingOSPrimaryAccount) / 8, 9);
    assert_eq!(std::mem::offset_of!(ICoreWebView2EnvironmentOptions6_Vtbl, AreBrowserExtensionsEnabled) / 8, 3);
}
