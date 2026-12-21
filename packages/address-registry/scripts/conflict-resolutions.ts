import type {ConflictResolution} from "./resolve.ts"

export const CONFLICT_RESOLUTIONS = [
  {
    address: "0:97ad93444915089e812238ff10abe9066d0b03ea3dba2a8630fb9c9f88aa455c",
    source: "address-book",
    name: "Walt 1",
  },
  {
    address: "0:91887059ba56a03790b0696d7a402ac0691dff62fcd398e813f97d3b2736fa58",
    source: "address-book",
    name: "Walt 2",
  },
  {
    address: "0:cf06c94efdae26faaa1d85092fc4daee78eba09e69c36dac051c1d8ffde35f40",
    source: "address-book",
    name: "Walt 3",
  },
  {
    address: "0:1b44ec553616b0e4551037038834bdf0bdaa1f0440e10f3331d9841585612a68",
    source: "address-book",
    name: "Walt 4",
  },
  {
    address: "0:6db0f022632b6269f0d4dbf8ea60a8448bbc2bcfc6812e31af8cc6405c268af7",
    source: "address-book",
    name: "Walt 5",
  },
  {
    address: "0:dd6ff02c59634745529b99a8d5beeea9f6c38a9188e6a7e96a424e3820c8ac0a",
    source: "address-book",
    name: "Walt 6",
  },
  {
    address: "0:023895aef955024920a291c6f3715e291df1b3dd254eafa8b09e21a2d58d5897",
    source: "address-book",
    name: "Walt 7",
  },
  {
    address: "0:f5066318091a8cfb530ec732104ce38f7783d92a6679ffcc0ce0960b0e94c7d0",
    source: "address-book",
    name: "Walt 8",
  },
  {
    address: "0:0c5684355f5410a923fb7dd59314905dc7ff157b28c9130671c7a4f17007e898",
    source: "address-book",
    name: "Walt 9",
  },
  {
    address: "0:23fe558cdf44249381aef36472e64a5072a24ba97fb61b2f5791da6013aec92d",
    source: "address-book",
    name: "Walt 10",
  },
  {
    address: "0:b7be71ac1b40e436db36721d9c20e82d44e78fc1e86a8ad15e00b1cc16831dcf",
    source: "address-book",
    name: "Walt 11",
  },
  {
    address: "0:55b7223f04dd1f2e1b3f28e4ad628fe6cab60004f280fb0a58cd27fc590b2eac",
    source: "address-book",
    name: "Walt 12",
  },
  {
    address: "0:c3f1da8ecda8f8cd42bace224ea3f1b6971eaa7f54c492d4d190527b4f573f7c",
    source: "address-book",
    name: "ByBit 1",
  },
  {
    address: "0:4a1f3ebcc66bdcefa90245bdf541a50ada1c688a487534b1587abffd93038834",
    source: "address-book",
    name: "ByBit 2",
  },
  {
    address: "0:cd525c15904d7b4027eae08b318624260f371ce8c9f4fcca0cdb7b583854107c",
    source: "address-book",
    name: "ByBit 3",
  },
  {
    address: "0:ae62a192da96e266161a702cc9f6de91c0c3441f17ceba51bc442dfb2031a30a",
    source: "address-book",
    name: "ByBit 4",
  },
  {
    address: "0:e3ce05c4da977132c24a3b102da8b5fbf2ea9173337b49de346e4a4b057f7579",
    source: "address-book",
    name: "ByBit 5",
  },
  {
    address: "0:e33ef85d174eb457c072d1ee10215b69ab9b64192f7421302ab1c8e26b7ad4bd",
    source: "address-book",
    name: "ByBit 6",
  },
  {
    address: "0:7f97f36dda3f7dedc9e12f8c09c4f89e7fbc17527ab3f67de4c3b155297a56e4",
    source: "address-book",
    name: "ByBit 7",
  },
  {
    address: "0:7d133d4e425c8e00de015513a44e66e6d163b21e71720aec7579965e5de28c55",
    source: "address-book",
    name: "ByBit 8",
  },
  {
    address: "0:f2dc1860686cd658987e2bed8216532d8c004460dadea907cc7d4ad7236c496b",
    source: "address-book",
    name: "ByBit 9",
  },
  {
    address: "0:4a1c20bc9a6f9294f75f1c87a7f383a8b73a483a2e6dcb3630ddbe78b3ccad00",
    source: "address-book",
    name: "ByBit 10",
  },
  {
    address: "0:99fbb6a40b0fddbe5fd0e71cab896a825dd5ae6c83dbb8deda0d09735f8e696b",
    source: "address-book",
    name: "ByBit 11",
  },

  {
    address: "0:8b070edb01a700f3f6a4624c7e086e036da86060ebb04f19908ee61a3537335f",
    source: "address-book",
    name: "Changelly 1",
  },

  {
    address: "0:04f3c1c795ac8905e31734362b149875ab9522ae5383ab7abb2e10da5da8ba82",
    source: "address-book",
    name: "Portals Market Deposit",
  },
  {
    address: "0:b39ec4a1b09985a39e11d46c06ce66c7239cdee20cb185d7fd18a5020b1ee402",
    source: "address-book",
    name: "Portals Market",
  },
  {
    address: "0:80d4123841167ca989ac912443cc99a4b9c1a87584536427ff6fd85c92395ae9",
    source: "address-book",
    name: "KuCoin 2",
  },
  {
    address: "0:b37e57033db21d10b950e6143b658c10c3bf425bd193025960aef7f22dbcf4fc",
    source: "address-book",
    name: "KuCoin 3",
  },
  {
    address: "0:07ce60b7e5f255a88c3707f3fbc79e2cf924ed6b4b7d09c6324f0ba2338a48fa",
    source: "address-book",
    name: "KuCoin 4",
  },
  {
    address: "0:5f00decb7da51881764dc3959cec60609045f6ca1b89e646bde49d492705d77f",
    source: "address-book",
    name: "OKX 9",
  },
  {
    address: "0:f9bdc0de461c1a2e002fada9550bbb095c8f9f73668d70c517a9cc7e050f8e5a",
    source: "address-book",
    name: "OKX 1",
  },
  {
    address: "0:9b9b739de2527ae72d21083f5198d710c7288453b4733e57ecadb2e189ac829c",
    source: "address-book",
    name: "OKX 129",
  },
  {
    address: "0:66a1e72196d64d6faf48fa4b2ea861f67b0484d2d14a59caf701d8c286ce44e5",
    source: "address-book",
    name: "OKX 10",
  },
  {
    address: "0:6c25b5f2fe5ef1a6a1978f611f61a50883fd50a0822b19176445fca931823263",
    source: "address-book",
    name: "OKX 134",
  },
  {
    address: "-1:386e6a793b70ed6235e67560183040734cfb2ef9c3cc720e758b767d6df748ef",
    source: "address-book",
    name: "Rangers Pool 1",
  },
  {
    address: "-1:f5ab0b1ce4ffe9c62776307f209da46f44901ad64991cbce9eab4242e9759768",
    source: "address-book",
    name: "Rangers Pool 2",
  },
  {
    address: "-1:1189458eea400d0c5dc5b1a22eda8dd009baba5465b2a99c5145733c07d9916c",
    source: "address-book",
    name: "HB Pool 1",
  },
  {
    address: "-1:bc8bbd5c4bba73f5fbb3402c5134e231df51336933e99ac365b866f3242e9c54",
    source: "address-book",
    name: "HB Pool 2",
  },
  {
    address: "-1:20429a7ba4a0fd1b306b72bde3bbd7da3e31161cf7ab859e2d1694a20e80d420",
    source: "address-book",
    name: "Very First Pool 1",
  },
  {
    address: "-1:dda1d87623c063a6fc4922b286e68c28e7f0b5459973919b570b71c62ee35913",
    source: "address-book",
    name: "Very First Pool 2",
  },
  {
    address: "0:18aa8e2eed51747dae033c079b93883d941cad8f65459f2ee9cd7474b6b8ed5d",
    source: "address-book",
    name: "DeDust Vault",
  },
  {
    address: "0:a9bc094e3b3a9c23f354c7007476ac3fcddd12af6aed4b4168337e47692c5323",
    source: "address-book",
    name: "DeDust Vault",
  },
  {
    address: "0:779dcc815138d9500e449c5291e7f12738c23d575b5310000f6a253bd607384e",
    source: "address-book",
    name: "StonFi DEX 1",
  },
  {
    address: "0:70a4118401bf8d823531a66011020565f02e05ff91ac5f1677769b00d6acd07a",
    source: "address-book",
    name: "StonFi DEX 2",
  },
  {
    address: "0:1061b9dbd4418ad166fc9a4def116e2f6c74f2bfb70e71f2653d643ceffebfa9",
    source: "address-book",
    name: "StonFi Router",
  },
  {
    address: "0:22bf722ec5803a64612e9ce819493b8c0736e98f045b5b0d3df96b04fa2a8a28",
    source: "address-book",
    name: "StonFi Router",
  },
  {
    address: "0:50fd4050bd1f6bc948ca0f08a3b688b2ca06b65a5fb2266e98f2097493e1c387",
    source: "address-book",
    name: "StonFi Router",
  },
  {
    address: "0:834fd7424f9da975fb0b356d1eeaa3f94f7720abb338520ef6ce419880fd7bb6",
    source: "address-book",
    name: "StonFi Router",
  },
  {
    address: "0:92e1411ae546892f33b2c8a89ea90390d8ff4cfbb917a643b91e73f706fdb9d1",
    source: "address-book",
    name: "StonFi Router",
  },
  {
    address: "0:a2ca9a0158d2043e56ab069d3851e3f2123e731f46431f1b9136a275590c7714",
    source: "address-book",
    name: "StonFi Router",
  },
  {
    address: "0:b1d070c9fc3c4bc43490c9fb04a8723c46ceb99f282f766783f516bbad8d7939",
    source: "address-book",
    name: "StonFi Router",
  },
  {
    address: "0:e1e681cfbdf4703eed9b3910460a82c43b859064a2f87e4e430f583275e346f6",
    source: "address-book",
    name: "StonFi Router",
  },
  {
    address: "0:f1fbe8d453d3d4b4796d3d8657ef0773222d123d8dca67c9ef3acd2266f40977",
    source: "address-book",
    name: "StonFi Router",
  },
  {
    address: "0:9b8ab637507230b99de26a55ea6d9cd4fef0cffcaafe2d1f15e835d5f5d38a43",
    source: "address-book",
    name: "TonAPI Gas Proxy 1",
  },
  {
    address: "0:1c06b78eb4c0c014b51308221f6263643746fe7be60b4831a8409051cba0306f",
    source: "address-book",
    name: "TonAPI Gas Proxy 2",
  },
  {
    address: "0:0bc884e676ba3dcaabe75cea71c38d6691ed0d6a89cfd95d2772c32f7be01262",
    source: "address-book",
    name: "TonAPI Gas Proxy 3",
  },
  {
    address: "0:f33f5a1e309236c21fd412b9d522e24a6a6ef3745c01f7ec7d731bc0f844c334",
    source: "address-book",
    name: "TonAPI Gas Proxy 4",
  },
  {
    address: "0:e3b375a5f71ea17bec125d3a88f6483575ee909b16010eefed9b64fe9b0d64e5",
    source: "address-book",
    name: "TonAPI Gas Proxy 5",
  },
  {
    address: "0:73727a419e7d7f1ae1c455e58ee432f26e3a75b31078f99cedcac403f47619be",
    source: "address-book",
    name: "TonAPI Gas Proxy 6",
  },
  {
    address: "0:d5a60826d1d4f157085d2bc751d037c61f1fe2d55322cd5bc0297456c513dd69",
    source: "address-book",
    name: "TonAPI Gas Proxy 7",
  },
  {
    address: "0:a1809e9a6f64adde7f0f485742968433a621a4f3b5e1c5920a7077d7b63c3411",
    source: "address-book",
    name: "TonAPI Gas Proxy 8",
  },
  {
    address: "0:c6f5916443f6f707139b108edce317ea52a8c4c5e5afaf9a3c6e93d64685d95d",
    source: "address-book",
    name: "TonAPI Gas Proxy 9",
  },
  {
    address: "0:695a70302a23c2b4a1b987a85efa97ecbb9d1595e6f3fe95259290e04b54cf1f",
    source: "address-book",
    name: "TonAPI Gas Proxy 10",
  },
  {
    address: "0:3bd3aad670168c4b1c6ec9bd29fdd65b139670b71d39c653fb5882430e1db58e",
    source: "address-book",
    name: "TonAPI Gas Proxy 11",
  },
  {
    address: "0:2fa8b698bd32c65e8c936341804a7acdea1f92e3d366be4b0e243debc3dc1260",
    source: "address-book",
    name: "TonAPI Gas Proxy 12",
  },
  {
    address: "0:463b36b05b642dcd8e7892796b4bf3e5aa67f1c73eec76d4be6fc2e0bcddb391",
    source: "address-book",
    name: "TonAPI Gas Proxy 13",
  },
  {
    address: "0:b6eacb041642f30b424d2f6f58795e6e932acefffa779326f1c256347820b4cd",
    source: "address-book",
    name: "TonAPI Gas Proxy 14",
  },
  {
    address: "0:87116a10bfc9cc340b837eb03b059ee162aaef9b6fa22dc9e435b3e73a173df9",
    source: "address-book",
    name: "TonAPI Gas Proxy 15",
  },
  {
    address: "0:51b3631fe3f915981f4114cdeb1237e850b7fae43055b13dbcdc96e50f1c16ce",
    source: "address-book",
    name: "TonAPI Gas Proxy 16",
  },
  {
    address: "-1:3333333333333333333333333333333333333333333333333333333333333333",
    source: "acton",
    name: "Elector Contract",
  },
  {
    address: "0:dddcd3cdad60af4c0d69389f567ad51d0c263fa4968d655ab424c69aadaf9322",
    source: "ton-assets",
    name: "Wallet Bot 1",
  },
  {
    address: "0:436a76c2794a88e3fbfec6b9c0374fc8db046f10868b835420d9937973a665d4",
    source: "ton-assets",
    name: "Wallet Bot 2",
  },
  {
    address: "0:6e814e6450e8c578067bb656298fb4d01397dd15018d7f34dc369eaba4c2111c",
    source: "ton-assets",
    name: "Wallet Bot 3",
  },
  {
    address: "0:83dfd552e63729b472fcbcc8c45ebcc6691702558b68ec7527e1ba403a0f31a8",
    source: "ton-assets",
    name: "TON Foundation (OLD)",
  },
  {
    address: "-1:5555555555555555555555555555555555555555555555555555555555555555",
    source: "acton",
    name: "Config Contract",
  },
  {
    address: "0:0000000000000000000000000000000000000000000000000000000000000000",
    source: "acton",
    name: "Zero Address",
  },
  {
    address: "0:b113a994b5024a16719f69139328eb759596c38a25f59028b146fecdc3621dfe",
    source: "acton",
    name: "Tether USD (USDT)",
  },
  {
    address: "-1:ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    source: "acton",
    name: "Blackhole Address",
  },
  {
    address: "0:310b71b340182396f5ba08903081a1ef6ab4df571a3ca7b05effa44c4a3b0f92",
    source: "address-book",
    name: "Megaton Finance DEX",
  },
  {
    address: "0:bffadd270a738531da7b13ba8fc403826c2586173f9ede9c316fab53bc59ac86",
    source: "address-book",
    name: "TONCO DEX Router",
  },
  {
    address: "0:ec85cfc7fd1009362e421b5a0141f510d6540107ab73e7829fda1ef9e97a75e3",
    source: "address-book",
    name: "Crypto Bot 2",
  },
  {
    address: "0:3d2cb74e041df056045d3ba4bef650f938c553db86d1dab1f80bc9c238fe3ffe",
    source: "ton-assets",
    name: "Rapira",
  },
  {
    address: "0:708545cef8fc0118022596a056044a61833e923613bf70fd1e25f033fefd8a3c",
    source: "ton-assets",
    name: "Rapira",
  },

  {
    address: "0:ad8afecfacc248996885d8be6824280f9f3a7e54c2f6080b7971b9f556c280c4",
    source: "ton-assets",
    name: "Crypto Bot",
  },
  {
    address: "0:ed1691307050047117b998b561d8de82d31fbf84910ced6eb5fc92e7485ef8a7",
    source: "ton-assets",
    name: "TON Believers Fund",
  },
  {
    address: "0:817438e5b0e6eb113ab74d73fc95f7ec19247dbe6ee27a42c3d0164d614c3ca1",
    source: "ton-assets",
    name: "Ourbit",
  },
  {
    address: "0:9a9cb80adfbd1662f5108766d73355ac2c03304fda1d25a479670e34efcd72b3",
    source: "ton-assets",
    name: "Marketapp Marketplace",
  },
  {
    address: "0:53191a57801de242aef8a4735c9cacc553f4b88f85869ee6ce89860b53924538",
    source: "ton-assets",
    name: "Marketapp Deployer",
  },
  {
    address: "0:e58d0685ac8e90a05c34bef9fa18375bb7ea090b7834197061a2cfaf4b6aa0e4",
    source: "ton-assets",
    name: "Marketapp Gift Sender",
  },
  {
    address: "0:a1376e8bf9f266ec7c6b11ce6e5cd02a9bda363b9ea888a2e239d2383572bc9a",
    source: "ton-assets",
    name: "AvanChange 2",
  },
  {
    address: "0:852443f8599fe6a5da34fe43049ac4e0beb3071bb2bfb56635ea9421287c283a",
    source: "address-book",
    name: "Fragment · Telegram Stars",
  },
  {
    address: "0:5e69bec3dfc448c32a5e81b37b619810cf00db6fc41f30cc18f28b89737a8f97",
    source: "address-book",
    name: "Fragment · Telegram Ads",
  },
  {
    address: "0:43512860d54980cf24d59868a30e679927fb1373c10964db7500edcdf690abc4",
    source: "address-book",
    name: "Telegram Stars Withdraw 2",
  },
  {
    address: "0:e6f3d8824f46b1efbab9afc684793428c55fed69b46a15a49be69a29bc49e530",
    source: "address-book",
    name: "Telegram Stars Withdraw 1",
  },
  {
    address: "0:2ecf5e47d591eb67fa6c56b02b6bb1de6a530855e16ad3082eaa59859e8d5fdc",
    source: "ton-assets",
    name: "Telegram Team",
  },
  {
    address: "-1:4d5c0210b35daddaa219fac459dba0fdefb1fae4e97a0d0797739fe050d694ca",
    source: "ton-assets",
    name: "BSC Bridge",
  },
  {
    address: "0:07235bc6bb0edde161be0ad7c3ad6a843cdb6652e2a32851057899996aaa9f59",
    source: "ton-assets",
    name: "BSC Bridge Collector",
  },
  {
    address: "-1:0ebd7ff9ca70e06e9e22a8922f5ae75211a9d6a34a8094e8e1587b606bdbb662",
    source: "ton-assets",
    name: "BSC Bridge Governance",
  },
  {
    address: "-1:dd24c4a1f2b88f8b7053513b5cc6c5a31bc44b2a72dcb4d8c0338af0f0d37ec5",
    source: "ton-assets",
    name: "ETH Bridge",
  },
  {
    address: "0:aecef20e5cb8c7dadbf7e60638b73848bd70aa6560ee2bd91484519728b22683",
    source: "ton-assets",
    name: "ETH Bridge Collector",
  },
  {
    address: "-1:3b9bbfd0ad5338b9700f0833380ee17d463e51c1ae671ee6f08901bde899b202",
    source: "ton-assets",
    name: "ETH Bridge Governance",
  },
  {
    address: "0:419712bc541c4489d6f1c38a105722d293b8847fd54f2717ad69142911b8be5c",
    source: "ton-assets",
    name: "Bitfinex 2",
  },
  {
    address: "0:94a7cf34ef6a4b5063500975d70c524cdc2e6ff465d38d5ee8bb7dcc8f7af45e",
    source: "ton-assets",
    name: "TON Coin Pool Withdraw 1",
  },
  {
    address: "0:011a8f0a0b36b779af033473274966666d1cd6fb4e77df679375fbd6f970d012",
    source: "address-book",
    name: "xRocket",
  },
  {
    address: "0:c1dc654b598ab84cda4f12372efed8907cedf0901865a58649087373e01b1c24",
    source: "address-book",
    name: "xRocket",
  },
  {
    address: "0:f069c060822b0443e87e1d6eb752223d9ad200fa54404f5ba95cf8a88b284290",
    source: "ton-assets",
    name: "Merchant WebMoney",
  },
  {
    address: "0:bdf3fa8098d129b54b4f73b5bac5d1e1fd91eb054169c3916dfc8ccd536d1000",
    source: "ton-assets",
    name: "Tonstakers master",
  },
  {
    address: "0:3349ddd903d5ff139df8f3f471855a86858de47cde9f992d108be5c58216e926",
    source: "ton-assets",
    name: "Omniston Escrow Minter",
  },
  {
    address: "0:ed53bc999e5a4af69a3f9c3de5376f7d90c487e1528f331e716dbe85903d5112",
    source: "ton-assets",
    name: "Notcoin Royalty",
  },
  {
    address: "-1:34517c7bdf5187c55af4f8b61fdc321588c7ab768dee24b006df29106458d7cf",
    source: "acton",
    name: "Log tests Contract",
  },
  {
    address: "0:555f3053e257130374bb831ae0e219e5e5f9ec0ca8f8a0d133369d3d690c64c2",
    source: "ton-assets",
    name: "Huobi Deposit",
  },
  {
    address: "0:7251e83282040cfd2387cf677b2864f7f021720fa040cda543a9194119442cea",
    source: "address-book",
    name: "Tonkeeper Battery Refunds",
  },
  {
    address: "0:85af78e8d035e920117cda654615cdf371d464480b629e110d3c5310d85ab362",
    source: "ton-assets",
    name: "Huobi",
  },
  {
    address: "0:3d1f01190ffb4e35f573ea5252d0f54a479be2122106ca3f40b907b01905675c",
    source: "address-book",
    name: "KTON Pool",
  },
  {
    address: "0:8e91b50381c36dd42accdb51f5cb5d96848568b4924f8079b1a5ae7e10f43eda",
    source: "address-book",
    name: "Binance 1",
  },
  {
    address: "0:ca1d9edeef40b3a9dbd9082f3767859547c3ce0bf641d09d58e33a3cf06fb309",
    source: "address-book",
    name: "Binance 2",
  },
  {
    address: "0:d8cd999fb2b1b384e6ca254c3883375e23111a8b78c015b886286c31bf11e29d",
    source: "address-book",
    name: "Pavel Durov 2",
  },
  {
    address: "0:f99b14600ae44d2f12b178e8c6eabd78892ae82c5e45b6898f9deb7eb203f9c4",
    source: "address-book",
    name: "Binance 3",
  },
  {
    address: "0:ec5b63fa9ee3f5ce8a4aa0d882623db186a0da9f4701b942d0f0c1f8a3b741b7",
    source: "address-book",
    name: "pKTON Pool",
  },
  {
    address: "0:fd8a466aeb13e02a3ce67411b41b44bcd11bd42636f0807acf6570ca73fc2c13",
    source: "address-book",
    name: "Durov's Caps",
  },
  {
    address: "0:193c98e9c7f542a1a0095bbf2a62d6d42b9f48b217b2b02460cda494729ee4fc",
    source: "address-book",
    name: "Orbit Bridge Polygon Minter",
  },
  {
    address: "0:1b589dd8d4780822f70cab5a6b1b56a79430b44f771994053b96e3d3e8b993a6",
    source: "address-book",
    name: "Omniston Escrow Minter 1",
  },
  {
    address: "0:1b973e97afa6feede2c059e6a020ad839fe83cd5888da6ed289077dcf44c18f7",
    source: "address-book",
    name: "Orbit Bridge Klaytn Governance",
  },
  {
    address: "0:253112d360ea06ea433477774b1ea80adf4a25dea218c0c36d11e964b735cffe",
    source: "address-book",
    name: "Orbit Bridge Klaytn Minter",
  },
  {
    address: "0:2d91b57ccac23be5eedf68ef0886ed2616d9ac83ea2c8fb826ad383f9a58d545",
    source: "address-book",
    name: "Orbit Bridge Vault",
  },
  {
    address: "0:4713df8361a3c2743ab60aa9f7e79193033cc34dda304b9d913d2fb22e621035",
    source: "address-book",
    name: "Omniston Escrow Minter 2",
  },
  {
    address: "0:5b77299489782fd852b8c86c079970b69af9e9c31513ed4f6d8fe9e89d75e7ae",
    source: "address-book",
    name: "Orbit Bridge Polygon Governance",
  },
  {
    address: "0:7c98d4e0a06e50c6a84e755162e97d0c3a392618d777ddcb7e446053f594f9a0",
    source: "address-book",
    name: "Orbit Bridge Governance",
  },
  {
    address: "0:9220c181a6cfeacd11b7b8f62138df1bb9cc82b6ed2661d2f5faee204b3efb20",
    source: "address-book",
    name: "StonFi Router pTON Wallet",
  },
  {
    address: "0:a5b03f281aefe1eea0943b3b2fccf4956aff5f9a56d2db1e681a787068f508a0",
    source: "address-book",
    name: "Split.tg Proxy",
  },
] as const satisfies readonly ConflictResolution[]
