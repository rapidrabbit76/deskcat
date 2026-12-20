const languagePicker = document.querySelector('#language');
const translations = {
  title: ['A little cat for your desk','책상 위에 사는 작은 고양이','デスクに住む小さな猫','住在桌上的小猫','住在桌上的小貓'],
  description: ['Design a 3D-printable desk cat that reacts to music, touch and coding. Customize the colors and download a 3MF project.','음악과 터치, 코딩에 반응하는 고양이를 꾸미고 3D 프린터용 3MF 파일을 받아보세요.','音楽やタッチ、コーディングに反応する猫をデザインして、3Dプリント用の3MFファイルをダウンロード。','设计一只会对音乐、触摸和编程做出反应的桌面猫，下载 3MF 项目。','設計一隻會對音樂、觸控和程式開發做出反應的桌面貓，下載 3MF 專案。'],
  navigation:['Navigation','사이트 메뉴','ナビゲーション','导航','導覽'], language:['Language','언어','言語','语言','語言'],auto:['Auto','자동','自動','自动','自動'], theme:['Switch theme','화면 테마 변경','テーマ切り替え','切换主题','切換主題'],
  reactions:['Reactions','반응','リアクション','反应','反應'], mac:['Mac app','Mac 앱','Macアプリ','Mac 应用','Mac App'],guide:['Build guide','제작 가이드','作り方','制作指南','製作指南'],
  headline:['A little cat for your desk.','책상 위에 사는 작은 고양이','デスクに住む小さな猫。','住在桌上的小猫。','住在桌上的小貓。'],
  intro:['Watch its eyes dance to music and smile when your code finishes.','음악에 맞춰 눈을 움직이고, 코드 작업이 끝나면 방긋 웃어요.','音楽に合わせて目が踊り、コードの処理が終わるとにっこり。','跟着音乐眨眼，代码跑完就笑给你看。','跟著音樂眨眼，程式跑完就笑給你看。'],
  design:['Design your cat','나만의 고양이 만들기','自分だけの猫を作る','设计你的小猫','設計你的小貓'],pet:['Pet DeskCat','고양이 쓰다듬기','猫をなでる','摸摸小猫','摸摸小貓'],
  choose:['Start with a palette, then make each color your own.','마음에 드는 조합을 고르고 색을 하나씩 바꿔보세요.','配色を選んで、好きな色に調整しましょう。','先选一套配色，再逐个调整颜色。','先選一組配色，再逐一調整顏色。'],
  expressions:['Expressions','표정 미리보기','表情のプレビュー','表情预览','表情預覽'],idle:['Idle','기본','通常','默认','預設'],smile:['Smile','웃음','笑顔','微笑','微笑'],heart:['Love','하트','ハート','爱心','愛心'],music:['Music','음악','音楽','音乐','音樂'],shock:['Zap','찌릿','ビリッ','闪电','閃電'],
  palette:['Palette','색 조합','配色','配色','配色'],reset:['Reset','기본값 복원','リセット','重置','重設'],body:['Body & paws','몸체와 발','体と足','身体和爪子','身體和爪子'],trim:['Ears & trim','귀와 테두리','耳と枠','耳朵和边框','耳朵和邊框'],eyes:['Eyes','눈빛','目の色','眼睛','眼睛'],
  milk:['Milk','우유','ミルク','牛奶','牛奶'],cheese:['Cheddar','치즈','チーズ','奶酪','起司'],dawn:['Dawn','새벽','夜明け','黎明','黎明'],peach:['Peach','복숭아','桃','蜜桃','蜜桃'],soda:['Soda','소다','ソーダ','苏打','蘇打'],sage:['Sage','쑥떡','よもぎ','鼠尾草','鼠尾草'],
  material:['Filament','필라멘트','フィラメント','耗材','耗材'],basic:['Basic','기본','標準','基础','基本'],matte:['Matte','무광','マット','哑光','霧面'],gloss:['Gloss','광택','光沢','亮光','亮面'],
  download:['Download 3MF','3MF 다운로드','3MFをダウンロード','下载 3MF','下載 3MF'],busy:['Preparing your file…','프로젝트 만드는 중…','ファイルを準備中…','正在生成文件…','正在產生檔案…'],
  hint:['Two colors for the X2D 0.4 mm nozzle. Set the eye color in the Mac app after printing.','X2D 0.4 mm용 2색 프로젝트예요. 눈빛은 출력 후 Mac 앱에서 설정하세요.','X2D 0.4 mmノズル用の2色プロジェクトです。目の色は印刷後にMacアプリで設定します。','适用于 X2D 0.4 mm 喷嘴的双色项目。打印后在 Mac 应用中设置眼睛颜色。','適用於 X2D 0.4 mm 噴嘴的雙色專案。列印後在 Mac App 設定眼睛顏色。'],
  previewError:['Preview unavailable. Reload the page.','미리보기를 불러오지 못했어요. 새로고침해 주세요.','表示できません。ページを再読み込みしてください。','无法预览，请刷新页面。','無法預覽，請重新整理頁面。'],
  downloadError:['Could not create the file. Check your connection and try again.','3MF를 만들지 못했어요. 연결을 확인하고 다시 시도하세요.','接続を確認し、もう一度お試しください。','文件生成失败，请检查网络后重试。','無法產生檔案，請檢查網路後重試。'],
  ready:['Slice in Bambu Studio. Eye color:','Bambu Studio에서 열어 슬라이스하세요. 눈빛','Bambu Studioでスライスしてください。目の色：','请在 Bambu Studio 中切片。眼睛颜色：','請在 Bambu Studio 中切片。眼睛顏色：'],
  reactTitle:['It’s all in the eyes.','눈빛으로 말해요.','目でおしゃべり。','眼睛会说话。','眼睛會說話。'],connect:['When you connect','Mac과 연결되면','Macにつながると','连接 Mac 时','連上 Mac 時'],connectText:['Two lightning bolts and a quick shiver greet your Mac.','양옆에 번개가 번쩍이고 눈이 잠깐 떨려요.','左右に稲妻が走り、目がブルッと震えます。','两边闪过闪电，眼睛轻轻一颤。','兩側閃過閃電，眼睛輕輕一顫。'],
  listen:['When music plays','음악을 재생하면','音楽を流すと','播放音乐时','播放音樂時'],listenText:['Seven bars in each eye follow the bass, mids and highs.','저음부터 고음까지 일곱 개의 막대가 양쪽 눈에서 움직여요.','低音から高音まで、左右の目で7本のバーが動きます。','双眼各有七条光柱，跟着高低音起伏。','雙眼各有七條光柱，跟著高低音起伏。'],
  done:['When work finishes','작업을 마치면','作業が終わると','任务完成时','任務完成時'],doneText:['A smile tells you Claude Code, OpenCode or Codex finished a task.','Claude Code, OpenCode, Codex가 보낸 완료 신호에 웃음으로 답해요.','Claude Code、OpenCode、Codexの完了通知に笑顔で応えます。','Claude Code、OpenCode 或 Codex 完成任务时，小猫会微笑。','Claude Code、OpenCode 或 Codex 完成任務時，小貓會微笑。'],
  macTitle:['Make it yours on Mac.','내 고양이답게','Macで好みの猫に。','在 Mac 上定制。','在 Mac 上自訂。'],macText:['Connect over Bluetooth on an Apple Silicon Mac. DeskCat stays in your menu bar when you close the window.','Apple Silicon Mac에서 Bluetooth로 연결하세요. 창을 닫아도 메뉴 막대에서 만날 수 있어요.','Apple Silicon搭載のMacでBluetooth接続。ウィンドウを閉じてもメニューバーに残ります。','通过蓝牙连接 Apple 芯片 Mac，关闭窗口后仍可从菜单栏访问。','透過藍牙連接 Apple 晶片 Mac，關閉視窗後仍可從選單列開啟。'],
  custom:['Eyes','눈 꾸미기','目の設定','眼睛','眼睛'],motion:['Motions','모션','動き','动作','動作'],agents:['Agents','에이전트','エージェント','智能体','代理程式'],general:['Settings','일반 설정','設定','设置','設定'],
  'eyes-settings':['Pick one of ten eye shapes, adjust color and size, and save a preset for each cat.','눈 모양 10개 중 하나를 고르고 색과 크기를 조절하세요. 기기별로 저장할 수 있어요.','10種類の目から選び、色と大きさを猫ごとに保存できます。','从十种眼形中选择，调整颜色和大小，按设备保存。','從十種眼形中選擇，調整顏色和大小，依裝置儲存。'],
  motions:['Try twelve motions, from a curious tilt to a pair of beating hearts.','갸우뚱하는 눈부터 두근거리는 하트까지 열두 가지 모션을 재생해 보세요.','首をかしげたり、ハートが弾んだり。12種類の動きを試せます。','试试十二种动作，从好奇地歪头到跳动的爱心。','試試十二種動作，從好奇地歪頭到跳動的愛心。'],
  'agents-dark':['Choose which events get a reaction. Only need approval alerts? Switch the rest off.','에이전트마다 반응할 순간을 골라요. 승인 요청에만 반응하도록 설정할 수도 있어요.','反応するタイミングを選べます。承認リクエストだけを有効にすることもできます。','为每个智能体选择响应的事件，也可以只保留审批提醒。','為每個代理程式選擇回應的事件，也可以只保留核准提醒。'],
  settingsText:['Choose from five languages and let your cat sleep when you lock your Mac.','다섯 언어 중 하나를 고르고, Mac을 잠그면 고양이도 잠들게 설정하세요.','5言語に対応。Macのロック時に猫を眠らせることもできます。','支持五种语言，还能让小猫在 Mac 锁屏时入睡。','支援五種語言，也能讓小貓在 Mac 鎖定時入睡。'],
  buildTitle:['Bring one home.','한 마리 데려오는 법','一匹迎えよう。','带一只回家。','帶一隻回家。'],buildText:['Start with the board and USB power. Print the case and dock when you’re ready.','보드와 USB 전원만 있으면 시작할 수 있어요. 케이스와 독은 나중에 만들어도 돼요.','まずはボードとUSB電源だけで始められます。ケースとドックは後からでも大丈夫。','先准备开发板和 USB 电源。外壳和底座可以稍后打印。','先準備開發板和 USB 電源。外殼和底座可以稍後列印。'],
  board:['Get the board','보드 준비하기','ボードを準備','准备开发板','準備開發板'],boardText:['Use the touch model and a USB-C data cable. A battery is optional.','터치 모델과 데이터 전송이 되는 USB-C 케이블을 준비하세요. 배터리는 선택 사항이에요.','タッチ対応モデルとUSB-Cデータケーブルを用意します。電池は任意です。','请选择触控版和 USB-C 数据线。电池可选。','請選觸控版和 USB-C 資料線。電池可選。'],
  install:['Install the firmware and Mac app','펌웨어와 Mac 앱 설치하기','ファームウェアとMacアプリをインストール','安装固件和 Mac 应用','安裝韌體和 Mac App'],instructions:['Install guide','설치 안내','インストール手順','安装指南','安裝指南'],installText:['Download the Mac app and firmware from the latest GitHub release. Check your board’s partition offset and size before flashing.','최신 GitHub 릴리스에서 Mac 앱과 펌웨어를 내려받으세요. 펌웨어를 기록하기 전에 파티션 주소와 크기를 확인하세요.','最新の GitHub リリースから Mac アプリとファームウェアをダウンロードしてください。書き込み前にパーティションの位置とサイズを確認してください。','从最新的 GitHub Release 下载 Mac 应用和固件。刷写前请检查分区地址和大小。','從最新的 GitHub Release 下載 Mac App 和韌體。燒錄前請檢查分割區位址和大小。'],
  print:['Print the case and dock','케이스와 독 출력하기','ケースとドックを印刷','打印外壳和底座','列印外殼和底座'],printText:['Open the 3MF as a project in Bambu Studio. The four plates contain the face, back, buttons and rings, and paw dock. Filament 1 is for the body and paws, filament 2 for the ears, trim, buttons and rings. Check the printer and materials before slicing. Colors and finishes are approximate.','3MF를 Bambu Studio에서 프로젝트로 여세요. 앞판, 뒷판, 버튼과 링, 앞발 독이 네 플레이트로 나뉩니다. 1번은 몸체와 발, 2번은 귀와 테두리, 버튼, 링입니다. 슬라이스 전에 프린터와 재질을 확인하세요. 색과 광택은 실제와 다를 수 있어요.','Bambu Studioで3MFをプロジェクトとして開きます。前面、背面、ボタンとリング、前足ドックの4枚です。材料1は本体と足、2は耳・枠・ボタン・リング用です。スライス前に機種と材料を確認してください。色と光沢は目安です。','在 Bambu Studio 中以项目打开 3MF。四块打印板分别为前壳、后壳、按钮和环、爪形底座。耗材 1 用于身体和爪子，2 用于耳朵、边框、按钮和环。切片前检查打印机和耗材。颜色和光泽仅供参考。','在 Bambu Studio 中以專案開啟 3MF。四塊列印板分別為前殼、後殼、按鈕和環、爪形底座。耗材 1 用於身體和爪子，2 用於耳朵、邊框、按鈕和環。切片前檢查印表機和耗材。顏色和光澤僅供參考。'],
  pair:['Pair your cat','처음 연결하기','ペアリング','首次配对','首次配對'],pairText:['Choose a language, allow Bluetooth and select your cat. Music reactions require macOS 14.2 or later and permission to record system audio.','언어를 고르고 Bluetooth를 허용한 뒤 내 기기를 선택하세요. 음악 반응은 macOS 14.2 이상과 시스템 오디오 녹음 권한이 필요합니다.','言語を選び、Bluetoothを許可して猫を選択します。音楽に反応するにはmacOS 14.2以降とシステムオーディオの録音許可が必要です。','选择语言，允许蓝牙并选择设备。音乐反应需要 macOS 14.2 或更高版本和系统音频录制权限。','選擇語言，允許藍牙並選擇裝置。音樂反應需要 macOS 14.2 以上版本和系統音訊錄製權限。'],
  faq:['Questions?','자주 묻는 질문','よくある質問','常见问题','常見問題'],q1:['Can I use it without a Mac?','Mac이 없어도 움직이나요?','Macがなくても動く？','没有 Mac 也能用吗？','沒有 Mac 也能用嗎？'],a1:['Yes. Once the firmware is installed, USB power is enough for blinking and looking around. Try touching the screen or shaking the cat.','네. 펌웨어 설치 후 USB 전원만 연결해도 깜빡이고 주변을 살펴요. 화면을 터치하거나 기기를 흔들어 보세요.','はい。書き込み後はUSB給電だけでまばたきし、辺りを見回します。タッチや振動にも反応します。','可以。刷写固件后接上 USB 电源就能眨眼、环顾四周。试试轻触屏幕或摇一摇。','可以。燒錄韌體後接上 USB 電源就能眨眼、環顧四周。試試輕觸螢幕或搖一搖。'],
  q2:['What if I code with music on?','음악과 코딩 반응이 겹치면요?','音楽と作業が重なったら？','边听音乐边编程会怎样？','邊聽音樂邊寫程式會怎樣？'],a2:['Music takes priority by default. When it stops, ongoing work shows again. You can change the priority in the app.','기본은 음악 우선이에요. 음악이 멈추면 진행 중인 작업이 다시 보여요. 앱에서 우선순위를 바꿀 수 있어요.','初期設定は音楽優先です。音楽が止まると作業中の表情に戻ります。優先順位はアプリで変更できます。','默认优先显示音乐，音乐停止后恢复工作表情。可在应用中调整优先级。','預設優先顯示音樂，音樂停止後恢復工作表情。可在 App 調整優先順序。'],
  q3:['Can it read my conversations?','고양이가 대화 내용을 읽나요?','会話の内容は読み取る？','会读取我的对话吗？','會讀取我的對話嗎？'],a3:['The integration sends event names like start, approval request and completion. Audio is analyzed on your Mac and never stored.','작업 시작, 승인 요청, 완료 같은 이벤트 이름만 보내요. 소리는 Mac에서 분석하고 저장하지 않아요.','開始、承認依頼、完了などのイベント名だけを送ります。音声はMac内で分析し、保存しません。','仅发送开始、审批请求、完成等事件名称。音频在 Mac 本地分析，不会保存。','僅傳送開始、核准請求、完成等事件名稱。音訊在 Mac 本機分析，不會儲存。'],top:['Back to top','맨 위로','上に戻る','回到顶部','回到頂端']
};
const languages = ['en','ko','ja','zh-Hans','zh-Hant'];
function browserLanguage() {
  for (const tag of navigator.languages || [navigator.language]) {
    const code = tag.toLowerCase().split('-')[0];
    if (code === 'zh') return /-(hant|tw|hk|mo)\b/i.test(tag) ? 'zh-Hant' : 'zh-Hans';
    if (languages.includes(code)) return code;
  }
  return 'en';
}
function t(key) {return translations[key][languages.indexOf(document.documentElement.lang)] ?? translations[key][0];}
function translate() {
  document.documentElement.lang = languagePicker.value === 'auto' ? browserLanguage() : languagePicker.value;
  document.title = `DeskCat | ${t('title')}`;
  document.querySelector('meta[name=description]').content=t('description');
  document.querySelectorAll('[data-t]').forEach(el=>el.textContent=t(el.dataset.t));
  document.querySelectorAll('[data-label]').forEach(el=>el.setAttribute('aria-label',t(el.dataset.label)));
  document.dispatchEvent(new Event('deskcat-language'));
}
try {const saved=localStorage.getItem('deskcat-language');if(languages.includes(saved))languagePicker.value=saved;}catch{}
languagePicker.hidden=false;
languagePicker.onchange=()=>{
  try{localStorage.setItem('deskcat-language',languagePicker.value);}catch{}
  translate();
};
translate();
