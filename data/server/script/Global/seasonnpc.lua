-- 野叟任务链脚本
-- Edited by peres
-- 2004/12/24 圣诞节前夜

IncludeLib("FILESYS");
IncludeLib("RELAYLADDER");	--排行榜
Include("\\script\\task\\newtask\\tasklink\\tasklink_head.lua"); -- 任务链的头文件
Include("\\script\\task\\newtask\\tasklink\\tasklink_award.lua"); -- 任务链的奖励头文件
Include("\\script\\event\\storm\\function.lua")	--Storm
Include("\\script\\lib\\awardtemplet.lua")
Include("\\script\\lib\\log.lua")
Include("\\script\\activitysys\\g_activity.lua")
Include("\\script\\activitysys\\playerfunlib.lua")

--Storm 真正的接新任务
function storm_goon_start(gameid, b_nonext)
	
	local nNum     = GetTask(ID_TASKLINK_LIMITNUM);
	
		-- 每天的限制次数 +1
		nNum = nNum + 1;
		SetTask(ID_TASKLINK_LIMITNUM, nNum);
		
	if b_nonext then return end
	tl_dealtask()
	Task_MainDialog()
end

-- 检测任务是否已经过了每天的限制
function checkTask_Limit()
	
-- 每天限制次数的处理
local nNowDate = tonumber(GetLocalDate("%y%m%d"));
local nOldDate = GetTask(ID_TASKLINK_LIMITDATE);
local nNum     = GetTask(ID_TASKLINK_LIMITNUM);
	
	if nNowDate~=nOldDate then
		
		SetTask(ID_TASKLINK_LIMITDATE, tonumber(GetLocalDate("%y%m%d")) );
		SetTask(ID_TASKLINK_LIMITNUM, 0);
		SetTask(ID_TASKLINK_LIMITCancelCount, 0);
		return 1;
		
	else
		-- 40 次的限制
		if nNum>=40 then
			Say("Ha! Ha! Vị thiếu hịêp này! Mỗi ngày làm 30 lần là đủ rồi! Ngày mai trở lại nhé!", 0);
			return 0;
		end;
		
		return 1;

	end;
	
end;
	
	
--Task_BuyGoods = {}
--Task_FindGoods = {}
--Task_ShowGoods = {}
--Task_FindMaps = {}
--Task_UpGround = {}
--Task_WorldMaps = {}
--Task_Level = {}
--Task_MainLevelRate = {}


-- 构造任务内存变量
Task_BuyGoods = AssignValue(Task_BuyGoods,TL_BUYGOODS)
Task_FindGoods = AssignValue(Task_FindGoods,TL_FINDGOODS)
Task_ShowGoods = AssignValue(Task_ShowGoods,TL_SHOWGOODS)
Task_FindMaps = AssignValue(Task_FindMaps,TL_FINDMAPS)
Task_UpGround = AssignValue(Task_UpGround,TL_UPGROUND)
Task_WorldMaps = AssignValue(Task_WorldMaps,TL_WORLDMAPS)

Task_MainTaskLink = AssignValue_TaskLink(Task_MainTaskLink,TL_LEVELLINK)
Task_MainLevelRate = AssignValue_TaskRate(Task_MainLevelRate,TL_MAINTASKLEVEL)

-- 构造奖励内存变量
Task_AwardBasic = AssignValue_Award(Task_AwardBasic,TL_AWARDBASIC)

-- 构造完成次数的奖励
Task_AwardLink = AssignValue_LinkAward(TL_AWARDLINK)

Task_AwardLoop = AssignValue_Award(Task_AwardLoop,TL_AWARDLOOP)

-- 构造对话内容内存变量
Task_TalkGoods = AssignValue_TaskTalk(Task_TalkGoods,TL_TASKGOODSTALK)
Task_TalkBuy = AssignValue_TaskTalk(Task_TalkBuy,TL_TASKBUYTALK)
Task_TalkShow = AssignValue_TaskTalk(Task_TalkShow,TL_TASKSHOWTALK)
Task_TalkFind = AssignValue_TaskTalk(Task_TalkFind,TL_TASKFINDMAPS)
Task_TalkUp = AssignValue_TaskTalk(Task_TalkUp,TL_TASKUPGROUNDTALK)
Task_TalkWorld = AssignValue_TaskTalk(Task_TalkWorld,TL_TASKWORLDTALK)


function Task_NewVersionAward()
	
	local nNum = GetTask(ID_TASKLINK_LIMITNUM);
	local nCancelNum = GetTask(ID_TASKLINK_LIMITCancelCount);
	DynamicExecuteByPlayer(PlayerIndex, "\\script\\huoyuedu\\huoyuedu.lua", "tbHuoYueDu:AddHuoYueDu", "yesourenwu")
	G_ACTIVITY:OnMessage("FinishYesou", nNum, nCancelNum);
	
	-- 每天完成第30个额外奖励
	if (nNum - nCancelNum) == 30 then
		Msg2Player("Hôm nay hoàn thành nhiệm vụ Dã Tẩu lần thứ 30, nhận được kinh nghiệm thêm!");
		tbAwardTemplet:GiveAwardByList({nExp_tl = 30000000}, "Phần thưởng kinh nghiệm hoàn thành nhiệm vụ Dã Tẩu hằng ngày")
	end
	
	-- 每天完成第40个额外奖励
	if (nNum == 40 and nCancelNum) == 0 then
		Msg2Player("Hôm nay hoàn thành liên tục nhiệm vụ Dã Tẩu lần thứ 40, nhận được kinh nghiệm thêm!");
		tbAwardTemplet:GiveAwardByList({nExp_tl = 100000000}, "Phần thưởng kinh nghiệm khi hoàn thành nhiệm vụ Dã Tẩu hằng ngày")
	end	
	
end


function main()

	--有盂兰节活动期间对话。
	local nDate = tonumber(GetLocalDate("%y%m%d"));
	if (nDate >= 60808 and nDate <= 60815) then
		local tab_Content = {
			"Xem còn nhiệm vụ gì để làm không/tasklink_entence",
		}
		tinsert(tab_Content, "Ta muốn làm một vòng Liên Hoa/menglanjie");
		tinsert(tab_Content, "Rời khỏi/Task_Wait");
		Say("Mấy năm nay chiến tranh triền miên, dân tình thống khổ. Phương trượng Thiếu Lâm tự muốn tổ chức thọ trai mừng Lễ Vu Lan để mọi người hưởng chút giây phút yên bình", getn(tab_Content), tab_Content);
		return
	end;
	
	tasklink_entence();
end;

function menglanjie()
	if (GetExtPoint(0) <= 0 or GetLevel() < 30) then
		Say("Xin lỗi! Chỉ có người chơi từ cấp <color=red>30, đã nạp thẻ<color> mới có thể tham gia hoạt động này", 0)
		return 
	end;
	local tab_Content = {
		"Ta muốn kết vòng Kim Liên Hoa [cần 9 Kim Liên Hoa]/#process(1)",
		"Ta muốn hợp thành vòng Mộc Liên Hoa [cần 9 Mộc Liên Hoa]/#process(2)",
		"Ta muốn hợp thành vòng Thủy Liên Hoa [cần 9 Thủy Liên Hoa]/#process(3)",
		"Ta muốn hợp thành vòng Hỏa Liên Hoa [cần 9 Hỏa Liên Hoa]/#process(4)",
		"Ta muốn hợp thành vòng Thổ Liên Hoa [cần 9 Thổ Liên Hoa]/#process(5)",
		"Chỉ đến thăm ông chút thôi!/Task_Wait"
	}
	Say("Chỉ cần ngươi đi thu thập đủ số Liên Hoa và <color=yellow>"..MAKING_COST.."<color> lượng ta sẽ giúp ngươi kết vòng hoa tuyệt đẹp. Nhưng lưu ý: mỗi ngày chỉ có thể kết được 2 vòng Liên Hoa cùng thuộc tính mà thôi.", getn(tab_Content), tab_Content);
end;

--{name, product}
MAKING_COST = 10000;
MAKING_COUNT = 9;
tab_Flower = {
	{1126, "Kim", 1131, 1760, 1761}, {1127, "Mộc", 1132, 1762, 1763}, {1128, "Thủy ", 1133, 1764, 1765}, {1129, "Hỏa", 1134, 1766, 1767}, {1130, "Thổ ", 1135, 1768, 1769}
}

function process(nIdx)
	if (nIdx < 1 or nIdx > getn(tab_Flower)) then
		return
	end;
	
	local nIndex;
	if (nIdx == 1) then
		nIndex = 1;
	elseif (nIdx == 2) then
		nIndex = 2;
	elseif (nIdx == 3) then
		nIndex = 3;
	elseif (nIdx == 4) then
		nIndex = 4;
	elseif (nIdx == 5) then
		nIndex = 5;
	end;
	
	Say("Muốn làm 1 vòng <color=yellow>"..tab_Flower[nIdx][2].." Liên Hoa<color> cần có 9 <color=yellow>"..tab_Flower[nIdx][2].."Liên Hoa<color>. Ngươi xác định làm chứ?", 2, "Đúng! Xin lão bối trổ tài!/#make_round("..nIndex..")", "Ta sẽ quay lại sau!/Task_Wait");
end;

function make_round(nIdx)
	if (GetCash() < MAKING_COST) then
		Say("Xin tìm đủ 10000 lượng rồi hãy quay lại! Ta ở đây chờ!", 1, "Được thôi! Ta đi lấy thêm tiền!/Task_Wait");
		return
	end;
	
	local nCount = CalcEquiproomItemCount(6,1,tab_Flower[nIdx][1],-1);
	if (nCount < 9) then
		Say("Ngươi hình như chưa đủ <color=yellow>"..tab_Flower[nIdx][2].." Liên Hoa<color=yellow>. Chưa đủ 9 <color=yellow>"..tab_Flower[nIdx][2].." Liên Hoa<color> thì ta không thể giúp ngươi kết vòng "..tab_Flower[nIdx][2].." Liên Hoa hoàn", 1, "Để ta đi chuẩn bị đã!/Task_Wait");
		return
	end;
	
	local nDate = tonumber(GetLocalDate("%y%m%d"));
	if (nDate ~= GetTask(tab_Flower[nIdx][4])) then
		SetTask(tab_Flower[nIdx][4], nDate);
		SetTask(tab_Flower[nIdx][5], 0);
	end;
	
	local nTimes = GetTask(tab_Flower[nIdx][5]);
	if (nTimes >= 2) then
		Say(tab_Flower[nIdx][2].."Hôm nay đã kết thành công 2 vòng rồi! Mai hãy đến nhé!", 0)
		return
	end;
	
	Pay(MAKING_COST);
	ConsumeEquiproomItem(9, 6, 1, tab_Flower[nIdx][1], -1);
	SetTask(tab_Flower[nIdx][5], nTimes + 1);
	AddItem(6, 1, tab_Flower[nIdx][3], 1, 0, 0, 0);
	Say("Vòng "..tab_Flower[nIdx][2].." Liên Hoa của ngươi đã kết xong. Hãy mang nó đến chỗ Lễ Quan đi!", 1, "Nhận vòng hoa/Task_Wait");
	Msg2Player("Bạn nhận được một"..tab_Flower[nIdx][2].." Liên Hoa hoàn");
end;
    
-- 任务链的入口
function tasklink_entence()

_TaskLinkDebug() -- 对于任务链无法进行下去的 BUG 修复

local myTaskTimes = tl_gettaskstate(1) -- 玩家进行到的次数
local myTaskLinks = tl_gettaskstate(2) -- 玩家进行到的链数
local myTaskLoops = tl_gettaskstate(3) -- 玩家进行到的环数
local myTaskCancel = tl_gettaskstate(4) -- 玩家可以取消的次数

local myCountLinks
local myCountTimes

local myCanceled = nt_getTask(1036)
local myTaskTime = GetGameTime() -- 获取游戏时间，用以判断玩家是否被封
local n = myTaskTime - nt_getTask(1029)
local myTaskInfo = ""


-- 如果玩家当前的状态为还未发奖的话，则重新发奖
if (tl_gettaskcourse() == 2) then
	Task_GiveAward()
	return
end

	if ( myCanceled == 10) then
		if (n < 605) then
			Task_Punish()
			return
		else
			myCanceled = 0
			nt_setTask(1036,0)
			Task_Confirm()
		end
	end

	if (tl_gettaskcourse() == 0) then
		-- 如果还没有开始野叟的任务链的话
		Say(" Vị này "..GetPlayerSex().." xem ra đã bôn ba giang hồ được một thời gian dài rồi nhỉ, có muốn tham gia khảo nghiệm nhiệm vụ liên tục của ta không?",3,"Được thôi! Ta không tin có nhiệm vụ nào làm khó dễ được ta/Task_Confirm","Ta muốn biết khảo nghiệm của ngươi nói có nội dung ra sao/Task_Info","Ta bận rồi, không rảnh ngồi tán gẫu với ông/Task_Exit");
	end
	
	if (tl_gettaskcourse() == 3) then

		-- 检测是否超过每天的限制
		if checkTask_Limit()~=1 then return end;
	
		myCountLinks = tl_counttasklinknum(2)
		myCountTimes = tl_counttasklinknum(1)
		
		Say(":<enter>Vị "..GetPlayerSex().." đã hoàn thành <color=yellow>"..myCountTimes.."<color>, nhiệm vụ này ngày hôm nay có thể thực hiện lại<color=yellow>"..(40 - GetTask(ID_TASKLINK_LIMITNUM)).."<color>, ngươi có muốn làm nữa không?",2,"Đương nhiên, mau cho ta biết nhiệm vụ tiếp theo là gì /Task_TaskProcess","Để ta nghỉ ngơi một lát đã! Ta bận rồi/Task_Wait");
	elseif (tl_gettaskcourse() == 1) then
		Task_MainDialog()
	end

end

-- 答应了野叟的考验，正式开始任务链
function Task_Confirm()
	if (GetLevel() < 1) then
		Talk(1,"","Đại hiệp hãy tu luyện đến cấp 1 rồi đến gặp ta !")
		return
	end

local myTaskID

-- 设置任务变量的数值，1020 号变量为任务链状态专用变量，其中的四个字节分别定义为：| ①次数 | ②链数 | ③环数 | ④取消剩余次数 |

tl_settaskstate(1,0) -- 正在进行第一次任务
tl_settaskstate(2,tl_getfirstlink()) -- 正在进行第一链任务
tl_settaskstate(3,tl_getfirstloop()) -- 正在进行第一环任务

tl_settaskstate(4,0) -- 剩余 0 次取消任务的机会
nt_setTask(DEBUG_TASKVALUE, 0);

tl_settaskstate(6,0)

storm_ask2start(4)	--Storm 开始挑战
tbLog:PlayerActionLog("TinhNangKey","NhanNhiemVuDaTau")
end


-- 进行下一次任务
function Task_TaskProcess()

local myTaskTimes = tl_gettaskstate(1) -- 玩家进行到的次数
local myTaskLinks = tl_gettaskstate(2) -- 玩家进行到的链数
local myTaskLoops = tl_gettaskstate(3) -- 玩家进行到的环数
local myTaskCancel = tl_gettaskstate(4) -- 玩家可以取消的次数


-- 检测是否超过每天的限制
if checkTask_Limit()~=1 then return end;

tl_taskprocess() -- 首先执行下一轮函数

storm_goon_start()	--Storm恢复

end


-- 任务链的主要控制面版
function Task_MainDialog()

local myTaskInfo = tl_gettaskinfo() -- 任务的详细信息
local myTaskTotalNum = tl_counttasklinknum(1) + 1; -- 总任务次数统计
local myTitleText = "";

if (myTaskInfo == nil) then
	myTaskInfo = ""
end

-- 设置任务状态为已经接了任务但未完成
tl_settaskcourse(1)


if myTaskTotalNum==0 or myTaskTotalNum==nil then
	myTitleText = "Dã Tẩu:<enter><enter>"..myTaskInfo;
else
	myTitleText = "Dã Tẩu:<enter><enter> Đây là <color=green>"..myTaskTotalNum.."<color> nhiệm vụ thứ, "..myTaskInfo;
end;

Say(myTitleText,
	4,
	"Biết rồi, để ta hoàn thành nhiệm vụ xong mới lại tìm ngươi/Task_Wait",
	"ta đã hoàn thành nhiệm vụ lần này, xin hãy kiểm tra lại!/Task_Accept",
	"Nhiệm vụ lần này khó quá, Ta muốn hủy bỏ không làm nữa/Task_CancelConfirm",
	"Ta muốn biết khảo nghiệm của ngươi nói có nội dung ra sao/Task_Info"
	);

-- 设置取消任务的标记为可以取消
nt_setTask(1045, 1);

end


-- 取消任务时给予玩家一次确认的机会
function Task_CancelConfirm()

local myTaskTimes = tl_gettaskstate(1) -- 玩家进行到的次数
local myTaskLinks = tl_gettaskstate(2) -- 玩家进行到的链数
local myTaskLoops = tl_gettaskstate(3) -- 玩家进行到的环数
local myTaskCancel = tl_gettaskstate(4) -- 玩家可以取消的次数

local myCountTimes = tl_counttasklinknum(1);  -- 玩家进行的任务总数

if (myTaskCancel==0) then
	
	Say(" Hiện tại bạn không có cơ hội nào để hủy bỏ nhiệm vụ, bạn chỉ có thể làm lại từ đầu thôi! Đồng thời phần thưởng tích lũy của bạn lúc trước sẽ được tính lại từ đầu.",
		3,
		"Đúng, ta không muốn làm nhiệm vụ quỷ quái này đâu/Task_NormalCancel",
		"Ta muốn sử dụng 100 mảnh sơn Hà Xã Tắc để hủy bỏ nhiệm vụ lần này/#Task_Cancel(2)",
		"Uhm! Để ta suy nghĩ lại đã/Task_Wait");
	
else
	
	Say(" Hiện tại bạn còn"..myTaskCancel.." số lần cơ hội hủy bỏ nhiệm vụ, bạn xác định hủy bỏ nhiệm vụ lần này đúng không?",
		2,
		"Đúng, ta không muốn làm nhiệm vụ quỷ quái này đâu/#Task_Cancel(1)",
		"Uhm! Để ta suy nghĩ lại đã/Task_Wait");
	
end

end


-- 正常的取消方式再确认一次
function Task_NormalCancel()

Say(" Bạn suy nghĩ kỹ hủy bỏ nhiệm vụ lần này đúng không?",2,"Đừng lôi thôi nữa! ta không muốn làm nhiệm vụ quỷ quái này đâu/#Task_Cancel(1)","Thôi để ta suy nghĩ lại đã!/Task_Wait");

end;


-- 1000 次以上的任务取消时需要放水晶
function Task_TotalCancel()
	GiveItemUI("Giao thủy tinh cho Dã Tẩu", "Nếu ngươi đã quyết hủy bỏ chuỗi nhiệm vụ, ta cũng không ngăn cản, hãy đặt vào viên Lục Thủy Tinh!", "Task_TotalCancel_Main", "Task_Wait");
end;


function Task_TotalCancel_Main(nCount)
	
	local nGenre,nDetail,nParticular,nLevel,nGoodsFive,nLuck = 0,0,0,0,0,0;
	local nIndex = 0;
	
	if nCount~=1 then
		Say("Dã Tẩu: Ngươi đưa gì cho ta vậy? Ta chỉ cần <color=yellow>1 viên Lục Thủy Tinh<color> thôi!", 0);
		return
	end;
	
	nIndex = GetGiveItemUnit(1);
	nGenre,nDetail,nParticular,nLevel,nGoodsFive,nLuck = GetItemProp(nIndex);
	
	if nGenre==4 and nDetail==240 and nParticular==1 then
		Task_Cancel(1);  -- 全部取消
	else
		Say("Dã Tẩu: Ngươi đưa gì cho ta vậy? Ta chỉ cần <color=yellow>1 viên Lục Thủy Tinh<color> thôi!", 0);
		return		
	end;
	
end;


-- 显示玩家当前的任务所进行的程度（调试用）
function Task_ProcessInfo()

local myTaskTimes = tl_gettaskstate(1) -- 玩家进行到的次数
local myTaskLinks = tl_gettaskstate(2) -- 玩家进行到的链数
local myTaskLoops = tl_gettaskstate(3) -- 玩家进行到的环数
local myTaskCancel = tl_gettaskstate(4) -- 玩家可以取消的次数

local myTaskType = tl_getplayertasktype()

local myTimes = tl_gettaskstate(1)
local myLinks = tl_gettaskstate(2)

local myCountTimes = tl_counttasklinknum(1)

-- local myTaskValue1 = tonumber(TabFile_GetCell(tl_gettasktextID(myTaskType),tl_gettasktablecol(),"TaskValue1"))
-- local myTaskValue2 = tonumber(TabFile_GetCell(tl_gettasktextID(myTaskType),tl_gettasktablecol(),"TaskValue2"))
	

-- local myMainValue = myTaskValue1 + (myTaskValue2 * (1+(myCountLinks+myTimes)*0.1))

-- local myMainValueText1 = "你目前的任务物品价值为: "..myTaskValue1.."  任务价值为: "..myTaskValue2.."<enter>".."你现在的任务总价值量为: "..myMainValue

--	Say("野叟：你现在进行到了第 "..myTaskLoops.." 环中的第 "..myTaskLinks.." 链中的第 "..myTaskTimes.." 次。<enter>你连续进行的次数为："..tl_counttasklinknum(1).." 次<enter>你连续进行的链数为："..tl_counttasklinknum(2).." 链<enter>"..myMainValueText1,0);

	Say(" Hiện tại người đã hoàn thành <color=yellow>"..myCountTimes.."<color> số lần nhiệm vụ ta giao cho, cần cố gắng hơn nhé!", 0);

end


-- 玩家已经完成任务前来给野叟验收
function Task_Accept()
	--2007-09-19 增加物品奖励时的背包空间判断
	if (CalcFreeItemCellCount() < 5) then
		Say("Hành trang đã đầy, hãy sắp xếp lại cho ngăn nắp.",0);
		return
	end;
local myTaskType = tl_getplayertasktype()

	if (myTaskType == 1) then
		GiveItemUI("Nhiệm vụ tìm vật phẩm"," ủa? Những thứ ta cần ngươi tìm được cho ta chưa?","Task_Accept_01","Task_Wait");
	elseif (myTaskType == 2) then
		GiveItemUI("Nhiệm vụ mua vật phẩm"," ủa? Những thứ ta cần ngươi tìm được cho ta chưa?","Task_Accept_02","Task_Wait");
	elseif (myTaskType == 3) then
		GiveItemUI("Nhiệm vụ hiển thị vật phẩm"," ủa? Những thứ ta cần ngươi tìm được cho ta chưa?","Task_Accept_03","Task_Wait");
	elseif (myTaskType == 4) then
		Task_Accept_04()
	elseif (myTaskType == 5) then
		Task_Accept_05()
	elseif (myTaskType == 6) then
		Task_Accept_06()
	else -- 异常处理
		Say(" Những thứ ngươi giao cho ta chưa đạt đúng yêu cầu, cố gắng hơn nhé!",0);
	end

end


-- 任务一的判断处理
function Task_Accept_01(nCount)
local myTaskGoods
local ItemGenre,DetailType,ParticularType,Level,nSeries,Luck

if ( nCount > 1 ) then
	Say(" Vị này "..GetPlayerSex()..", Ngươi bỏ nhiều đồ vô như vậy xem tới ta hoa cả mắt, từ từ thôi nào!",0);
	return 0
elseif ( nCount == 0) then
	Say(" Vị này "..GetPlayerSex()..", ngươi có thật đã bỏ vào thứ ta cần không? Không phải lão phu hoa mắt chứ?",0);
	return 0
end

	ItemGenre,DetailType,ParticularType,Level,nSeries,Luck = GetItemProp(GetGiveItemUnit(1))
--	magictype , p1, p2, p3 = GetItemMagicAttrib(nItemIndex, 1)
	myTaskGoods = {ItemGenre,DetailType,ParticularType,nSeries,Level}
	
--	tl_print ("野叟检验了物品："..ItemGenre..DetailType..ParticularType..nSeries..Level)
	
	if (tl_checktask(myTaskGoods) == 1) then
		RemoveItemByIndex(GetGiveItemUnit(1)) -- 删除玩家身上的物品
		Task_AwardRecord()
		Task_GiveAward()
		-- 发奖处理
	else
		Say(" Những việc bạn làm chưa đạt đúng yêu cầu, cố gắng hơn nhé!",0);
	end
end


-- 任务二的判断处理
function Task_Accept_02(nCount)

local myTaskGoods
local ItemGenre, DetailType, ParticularType, Level, nSeries, Luck
local magictype,p1,p2,p3
local i,n,m = 0,0,0

if ( nCount > 1 ) then
	Say(" Vị này "..GetPlayerSex()..", Ngươi bỏ nhiều đồ vô như vậy xem tới ta hoa cả mắt, từ từ thôi nào!",0);
	return 0
elseif ( nCount == 0) then
	Say(" Vị này "..GetPlayerSex()..", ngươi có thật đã bỏ vào thứ ta cần không? Không phải lão phu hoa mắt chứ?",0);
	return 0
end

	for i=1,6 do
		ItemGenre,DetailType,ParticularType,Level,nSeries,Luck = GetItemProp(GetGiveItemUnit(1))
		magictype , p1, p2, p3 = GetItemMagicAttrib(GetGiveItemUnit(1), i)
		myTaskGoods = {ItemGenre,DetailType,ParticularType,Level,nSeries,magictype,p1,p2,p3}
--		tl_print("检验了魔法属性 "..i.." :".." 魔法 ID 为: "..magictype.."  魔法参数1为: "..p1.."  魔法参数2为: "..p2.." 魔法参数3为: "..p3);
		n = tl_checktask(myTaskGoods)
		if (n == 1) then
			m = 1
		end
	end
	
	if (m == 1) then
		RemoveItemByIndex(GetGiveItemUnit(1)) -- 删除玩家身上的物品
		Task_AwardRecord()
		Task_GiveAward()
	else
		Say(" Những việc bạn làm chưa đạt đúng yêu cầu, cố gắng hơn nhé!",0);
	end
	
end


-- 任务三的判断处理
function Task_Accept_03(nCount)

local myTaskGoods
local magictype,p1,p2,p3
local i,n,m = 0,0,0

if ( nCount > 1 ) then
	Say(" Vị này "..GetPlayerSex()..", Ngươi bỏ nhiều đồ vô như vậy xem tới ta hoa cả mắt, từ từ thôi nào!",0);
	return 0
elseif ( nCount == 0) then
	Say(" Vị này "..GetPlayerSex()..", ngươi có thật đã bỏ vào thứ ta cần không? Không phải lão phu hoa mắt chứ?",0);
	return 0
end

	for i=1,6 do -- 循环历遍所有的魔法属性看看是否有合适的
		magictype,p1,p2,p3 = GetItemMagicAttrib(GetGiveItemUnit(1),i)
		myTaskGoods = {magictype,p1,p2,p3}
		n = tl_checktask(myTaskGoods)
		if (n == 1) then
			m = 1
		end
	end	

	if (m == 1) then
		Task_AwardRecord()
		Task_GiveAward()
		-- 发奖处理
	else
		Say(" Những việc bạn làm chưa đạt đúng yêu cầu, cố gắng hơn nhé!",0);
	end
	
end


-- 任务四的判断处理
function Task_Accept_04()

	if (tl_checktask() == 1) then
		Task_AwardRecord()
		Task_GiveAward()
		-- 发奖处理
	else
		Say(" Những việc bạn làm chưa đạt đúng yêu cầu, cố gắng hơn nhé!",0);
	end
	
end


-- 任务五的判断处理
function Task_Accept_05()

	if (tl_checktask() == 1) then
		Task_AwardRecord()
		Task_GiveAward()
		-- 发奖处理
	else
		Say(" Những việc bạn làm chưa đạt đúng yêu cầu, cố gắng hơn nhé!",0);
	end
	
end



-- 任务六的判断处理
function Task_Accept_06()
	
	if (tl_checktask()==1) then
		Task_AwardRecord()
		Task_GiveAward()
		return 1
	else
		Say(" Hahaha! Vị này "..GetPlayerSex()..", ta tuy bất tài, những cũng hiểu được chữ tín trên giang hồ, ngươi còn chưa thu thập đủ mảnh sơn Hà Xã Tắc mà ta yêu cầu sao có thể đến lãnh thưởng đây?",0);
		return 0
	end

end



-- 玩家选择取消任务的处理
-- 传入参数 nType：取消任务的方法，1为用取消机会来取消，2为用 100 张山河社稷图碎片来取消
function Task_Cancel(nType)

local myTaskTimes = tl_gettaskstate(1) -- 玩家进行到的次数
local myTaskLinks = tl_gettaskstate(2) -- 玩家进行到的链数
local myTaskLoops = tl_gettaskstate(3) -- 玩家进行到的环数
local myTaskCancel = tl_gettaskstate(4) -- 玩家可以取消的次数
local myCanceled = nt_getTask(1036) -- 玩家已经恶意取消了多少次
local myMapNum = nt_getTask(1027) -- 看看玩家身上有多少个山河社稷图残片

local myNewCancel = GetTask(DEBUG_TASKVALUE);  -- 备份的取消机会

local nTotalTaskNum = tl_counttasklinknum(1); -- 获取当前玩家一共做了多少次任务

-- 如果不是从主面版进入的状态，则不能进行以下的取消过程
if nt_getTask(1045)~=1 then
	return
end;

-- 判断是否存在刷取消机会的行为
if _CancelTaskDebug()~=1 then
	Say("Uhm! Bạn trẻ này hình như không còn cơ hội hủy bỏ ", 0);
	return
end;

-- 检测是否超过每天的限制
if checkTask_Limit()~=1 then return end;

	if (nType==2) then
		if (myMapNum>=100) then
			myMapNum = myMapNum - 100;
			nt_setTask(1027, myMapNum);
			myTaskCancel = myTaskCancel + 1;
			Msg2Player("Bạn đã sử dụng 100 mảnh sơn Hà Xã Tắc để hủy bỏ nhiệm vụ này!");
			Msg2Player("Mảnh sơn Hà Xã Tắc hiện tại của bạn còn dư "..myMapNum.." Tấm!");
		else
			Say(" ngươi có đúng đã mang <color=yellow>100<color> mảnh sơn Hà Xã Tắc không? Ta có nhìn lầm không vậy?",0);
			return
		end;
	end;

	if (myTaskTimes == 0) and (myTaskLinks == tl_getfirstlink()) then
	
		if (myTaskCancel == 0) then
		
			myCanceled = myCanceled + 1
			nt_setTask(1036,myCanceled)
	
			if ( myCanceled > 2) then -- 如果玩家连续在初期取消了三次任务，则作处罚
				myCanceled = 10	
				nt_setTask(1036,myCanceled)
				nt_setTask(1029,GetGameTime())
				Task_Punish()
				
				return
				
			end
			
		end
		
		-- 重新随机派发新的任务
		SetTask(ID_TASKLINK_LIMITCancelCount, GetTask(ID_TASKLINK_LIMITCancelCount) + 1); -- 增加当天的取消次数
		storm_ask2start(4)	--Storm 开始挑战
		
		return
		
	end

	if (myTaskCancel >= 1) then -- 如果玩家还有机会取消的话则继续随机当前等级的任务
	
		-- 写入取消任务时的 LOG
		_WriteCancelLog(nType, nTotalTaskNum, myTaskCancel);
		
		myTaskCancel = myTaskCancel - 1
		
		tl_settaskstate(4,myTaskCancel)
		
		nt_setTask(DEBUG_TASKVALUE, myTaskCancel);
			
	else
		-- 写入取消任务时的 LOG
		_WriteCancelLog(nType, nTotalTaskNum, myTaskCancel);
	
		tl_settaskstate(1,0) -- 正在进行第一次任务
		tl_settaskstate(2,tl_getfirstlink()) -- 正在进行第一链任务
		tl_settaskstate(3,0) -- 从第 0 环开始
		
		tl_settaskstate(4,0) -- 剩余 0 次取消任务的机会
		nt_setTask(DEBUG_TASKVALUE, 0);
		
		tl_settaskstate(6,0) -- 当前的链进行了 0 次
		nt_setTask(1036,0) -- 惩罚次数累积变为 0 
		-- 在这里记录一下任务的总数
		nt_setTask(1044, tl_counttasklinknum(1));
		
		Msg2Player("<color=yellow>Chuỗi nhiệm vụ Dã Tẩu đã xóa bỏ hoàn toàn, bây giờ sẽ phải làm lại từ nhiệm vụ đầu tiên<color>!");
	end
	
	-- 设置取消任务的标记为不可以取消
	nt_setTask(1045, 2);
	
	-- 重新随机派发新的任务
	SetTask(ID_TASKLINK_LIMITCancelCount, GetTask(ID_TASKLINK_LIMITCancelCount) + 1); -- 增加当天的取消次数
	storm_ask2start(4)	--Storm 开始挑战
end;


-- 听野叟解释整个任务链的过程与方法
function Task_Info()
	Talk(4,
		"tasklink_entence",
		" Lần này ta đã sắp xếp các loại khảo nghiệm nhiệm vụ nhỏ để thử thách võ thuật cũng như tính kiên nhẫn của các vị anh hùng hào kiệt đây.",
		" Mỗi lần hoàn thành nhiệm vụ đều có <color=red>phần thưởng tương ứng<color> cho các vị, nếu có thể liên tục hoàn thành nhiệm vụ được đặt ra thì có được <color=red>lễ vật tốt hơn<color>dâng tặng riêng, nếu như ai đó có thể đạt đến <color=red>8000<color> nhiệm vụ sẽ nhận được <color=red>sự đền đáp đến bất ngờ<color>!",
		" Nếu như ngươi bỏ qua một nhiệm vụ trong số nhiệm vụ thì tính lại từ nhiệm vụ ban đầu. Nhưng mà, ta có lúc cũng cho cơ hội hủy bỏ nhiệm vụ, để xem ngươi nắm bắt ra sao thôi!",
		" Sao rồi? Người thanh niên có muốn tiếp nhận sự khảo nghiệm của ta không?"
		);
end


-- 拒绝了野叟的考验提议
function Task_Exit()

	if (GetSex() == 0) then
		Say(" Hahaha! Đợi sau khi vị đại hiệp này thông qua khảo nghiệm xong nhận được các phần thưởng phong phú, tự nhiên lại biết đến tìm ta thôi!",0);
	else
		Say(" Hahaha! Đợi sau khi vị nữ hiệp này thông qua khảo nghiệm xong nhận được các phần thưởng phong phú, tự nhiên lại biết đến tìm ta thôi!",0);
	end

end


-- 在做任务的过程中退出野叟的对话，不作任何处理
function Task_Wait()

end


function Task_Punish()
	Say(" Vị này "..GetPlayerSex().." Có phải gấp lắm không, khảo nghiệm của ta sắp xếp khó đến như vậy ư? Lần sau đến vậy!",0);
	return 0
end



--  //////////////////////////////////////////////////////////////
-- //                     发予奖励的处理                       //
--//////////////////////////////////////////////////////////////

function Task_GiveAward()

	local i
	
	local myAward
	local myLinkAward,myLoopAward
	
	local myGoodsText = ""
	local ShowText = {"","",""}

	local nTotalTaskNum = tl_counttasklinknum(1); -- 获取当前玩家一共做了多少次任务
	if (nTotalTaskNum ~= 0 and mod(nTotalTaskNum, 10) == 0 and GetTask(TKS_TASKLINK_SPITEM) ~= nTotalTaskNum) then
		SetTask(TKS_TASKLINK_SPITEM, nTotalTaskNum);
		local tbItem = {tbProp = {6, 1, 2374, 1, 0, 0}}
		tbAwardTemplet:GiveAwardByList(tbItem, "seasonnpc_10task")
		Msg2Player(format("Chúc mừng đại hiệp đã hoàn thành liên tiếp %d nhiệm vụ Dã Tẩu, nhận được phần thưởng %s!", 10, "Bảo rương thần bí của Dã Tẩu"));
	end

	--tl_print ("给链奖励和环奖励发奖完毕！！！");
	local nTongValue;
	myAward, nTongValue = tl_giveplayeraward(1);
	if (not nTongValue) then
		nTongValue = 0;
	end	
	local nBeishu = greatnight_huang_event(4);
	if (nBeishu > 0) then
		nTongValue = floor(nTongValue / nBeishu);
	end;
	
	for i=1,3 do
	--	tl_print ("得到金钱奖励！");
		if (myAward[i][1] == 1) then
			ShowText[i] = "Nhận được"..myAward[i][9].."/3".."/"..myAward[i][2].."/SelectAward_Money"
		elseif (myAward[i][1] == 2) then
			ShowText[i] = "Nhận được"..myAward[i][9].."/4".."/"..myAward[i][2].."/SelectAward_Exp"
		elseif (myAward[i][1] == 3) then
			myGoodsText = myAward[i][3]..","..myAward[i][4]..","..myAward[i][5]..","..myAward[i][6]..","..myAward[i][7]..","..myAward[i][8]
			ShowText[i] = "Nhận được"..myAward[i][9].."/5".."/"..myGoodsText.."/mySG"
		elseif (myAward[i][1] == 4) then
			if (myAward[i][10]==1) then
				myGoodsText = myAward[i][3]..","..myAward[i][4]..","..myAward[i][5]..","..myAward[i][6]..","..myAward[i][7]..","..myAward[i][8]
				ShowText[i] = myAward[i][9].."/6".."/"..myGoodsText.."/mySG"
			elseif (myAward[i][10]==2) then
				ShowText[i] = myAward[i][9].."/6".."/"..myAward[i][2].."/SelectAward_Exp"
			elseif (myAward[i][10]==3) then
				ShowText[i] = myAward[i][9].."/6".."/"..myAward[i][2].."/SelectAward_Money"
			end
			
		elseif (myAward[i][1] == 5) then
			ShowText[i] = "Nhận được"..myAward[i][9].."/7".."/"..myAward[i][1].."/SelectAward_Cancel"
		end
		
	end
	
	tl_print(ShowText[1])
	tl_print(ShowText[2])
	tl_print(ShowText[3])
	
	Prise( "Ngươi vất vả quá, xin mời vị "..GetPlayerSex().." Chọn món mình thích đi!",ShowText[1],ShowText[2],ShowText[3] );
	
	--tl_print ("发奖完毕！！！！！");

end



-- 在已经确认了任务完成但是还未发奖时的变量处理，以防玩家刷奖
function Task_AwardRecord()
	--Storm 加积分
	local filename = tl_gettasktextID(tl_getplayertasktype())
	local tabcol = tl_gettasktablecol()
	local myTaskValue1 = tonumber(TabFile_GetCell(filename,tabcol,"TaskValue1"))
	local myTaskValue2 = tonumber(TabFile_GetCell(filename,tabcol,"TaskValue2"))
	local myMainValue = myTaskValue1 + myTaskValue2
	storm_addpoint(4, myMainValue)
	
	tl_settaskcourse(2) -- 任务的进展程度为2，即是还没有发奖
	nt_setTask(1037, GetGameTime() + tonumber(GetLocalDate("%H%M%S")));
end



-- 选择了物品的奖励
-- PS：因为考虑到任务面版的传入字符不能超过 32 个，所以这个过程简写成 mySG
function mySG(myQuality,myGenre,myDetail,myParticular,myLevel,myFive)

-- 防止多个面版弹出来刷奖励的处理
if (tl_gettaskcourse() == 3) then
	Say("Ngươi đã lãnh thưởng rồi! Định gạt già này à?",0);
	return
end
	--2007-09-19 增加物品奖励时的背包空间判断
	if (CalcFreeItemCellCount() < 5) then
		Say("Hành trang đã đầy, hãy sắp xếp lại cho ngăn nắp.",0);
		return
	end;
	
--	tl_print("得到了奖励物品编号："..myQuality..myGenre..myDetail..myParticular..myLevel..myGoodsFive);
	if (myQuality == 0) then
		local nItemIndex =  AddItem(myGenre,myDetail,myParticular,myLevel,myFive,0,0)
		if (GetProductRegion() == "vn") then
			-- LLG_ALLINONE_TODO_20070802
			if (myDetail==238) or (myDetail==239) or (myDetail==240) or (myDetail==252) then
				WriteLog(" [Ghi nhớ nhận phần thưởng]"..date(" [%y năm %m tháng %d ngày  %H giờ %M phút]")..": Tài khoản"..GetAccount()..", nhân vật"..GetName().."Trong nhiệm vụ liên tiếp nhận được phần thưởng là bảo thạch, số thứ tự loại bảo thạch là:"..myDetail)
			elseif (myGenre == 6 and myDetail == 1 and myParticular ==1475) then
				local nLastTime = FormatTime2Number(GetCurServerTime() + 7*24*60*60);
				local nYear = floor(nLastTime / 100000000);
				local nMMDD = mod(floor(nLastTime / 10000) , 10000);
				SetItemMagicLevel(nItemIndex, 1, GetTask(TSK_TASKLINK_SEANSONPOINT));
				SetItemMagicLevel(nItemIndex, 2, nYear);
				SetItemMagicLevel(nItemIndex, 3, nMMDD);
				SyncItem(nItemIndex);
				WriteLog(format("[Log phần thưởng chuỗi nhiệm vụ Dã Tẩu]%s: Tài khoản %s, nhân vật %s hoàn thành chuỗi nhiệm vụ Dã Tẩu nhận được điểm Tích lũy Dã Tẩu (điểm kinh nghiệm: %d)",
					date(" [%y năm %m tháng %d ngày  %H giờ %M phút]"),
					GetAccount(),
					GetName(),
					GetTask(TSK_TASKLINK_SEANSONPOINT)
				))
				SetTask(TSK_TASKLINK_SEANSONPOINT, 0);
			end
		else
			WriteLog(" [Ghi nhớ nhận phần thưởng]"..date(" [%y năm %m tháng %d ngày  %H giờ %M phút]").." [mật mã:"..GetAccount().."] [nhân vật:"..GetName().."]".."Nhận được 1 "..szName);
		end
	else
		AddGoldItem(0,myGenre)
		AddGlobalNews("Người chơi "..GetName().." đã hoàn thành nhiệm vụ Dã Tẩu nên đã nhận được 1 trang bị Hoàng Kim!!!");
		WriteLog(" [Ghi nhớ nhận phần thưởng]"..date(" [%y năm %m tháng %d ngày  %H giờ %M phút]")..": Tài khoản"..GetAccount()..", nhân vật"..GetName().."Trong nhiệm vụ liên tiếp nhận được phần thưởng là trang bị Hoàng Kim số thứ tự là:"..myGenre)
	end
	Msg2Player("Bạn nhận được một phần thưởng nhiệm vụ!");
	
	tl_settaskcourse(3)
	PayPlayerLinkAward();
	
	local nBeishu = greatnight_huang_event(4);
	local nTongValueGift = GetTaskTemp(TASKID_TONG_TASKLINKTEMP);
	if (nBeishu > 0) then
		nTongValueGift = floor(nTongValueGift / nBeishu);
	end;
	tongaward_tasklink(nTongValueGift);	--加上门派奖励
	Task_NewVersionAward()
end

-- 选择了金钱的奖励
function SelectAward_Money(nAward)

-- 防止多个面版弹出来刷奖励的处理
if (tl_gettaskcourse() == 3) then
	Say("Ngươi đã lãnh thưởng rồi! Định gạt già này à?",0);
	return
end

	Earn(nAward)
	Msg2Player("Bạn nhận được <color=green>"..nAward.."<color> lượng  bạc");
	
	tl_settaskcourse(3)	
	PayPlayerLinkAward();
	
	-- 如果奖励的金钱数量大于 30W，则记LOG
	if nAward>=300000 then
		WriteLog(" [Ghi nhớ chuỗi nhiệm vụ]"..
				 date(" [%y năm %m tháng %d ngày  %H giờ %M phút]")..
				 " [Tài khoản]"..GetAccount()..
				 " [Nhân vật]"..GetName()..
				 "Trong nhiệm vụ liên tiếp nhận được<money>"..nAward.."</money>phần thưởng là lượng bạc!");
	end;
	local nBeishu = greatnight_huang_event(4);
	local nTongValueGift = GetTaskTemp(TASKID_TONG_TASKLINKTEMP);
	if (nBeishu > 0) then
		nTongValueGift = floor(nTongValueGift / nBeishu);
	end;
	tongaward_tasklink(nTongValueGift);	--加上门派奖励
	Task_NewVersionAward()
end

-- 选择了经验值的奖励
function SelectAward_Exp(nAward)

-- 防止多个面版弹出来刷奖励的处理
if (tl_gettaskcourse() == 3) then
	Say("Ngươi đã lãnh thưởng rồi! Định gạt già này à?",0);
	return
end

	tl_addPlayerExp(nAward)
	Msg2Player("Bạn nhận được <color=green>"..nAward.."<color> điểm kinh nghiệm");
	
	tl_settaskcourse(3)
	PayPlayerLinkAward();
	local nBeishu = greatnight_huang_event(4);
	local nTongValueGift = GetTaskTemp(TASKID_TONG_TASKLINKTEMP);
	if (nBeishu > 0) then
		nTongValueGift = floor(nTongValueGift / nBeishu);
	end;
	tongaward_tasklink(nTongValueGift);	--加上门派奖励
	Task_NewVersionAward()
end

-- 选择再随机一次的奖励
function SelectAward_Change(nAward)

-- 防止多个面版弹出来刷奖励的处理
if (tl_gettaskcourse() == 3) then
	Say("Ngươi đã lãnh thưởng rồi! Định gạt già này à?",0);
	return
end

	Msg2Player("Bạn có thêm cơ hội nhận được một phần thưởng ngẫu nhiên!");
	
	tl_settaskcourse(3)
	PayPlayerLinkAward();

end

-- 选择了取消的机会
function SelectAward_Cancel(nAward)

local myCancel = 0;
local myNewCancel = GetTask(DEBUG_TASKVALUE);

	-- 防止多个面版弹出来刷奖励的处理
	if (tl_gettaskcourse() == 3) then
		Say("Ngươi đã lãnh thưởng rồi! Định gạt già này à?",0);
		return
	end


	
	myCancel = tl_gettaskstate(4)
	myCancel = myCancel + 1
	
	if myNewCancel==0 then
		myNewCancel = myCancel;
	else
		myNewCancel = myNewCancel + 1;		
	end;
	
	if myNewCancel<=254 then
		-- 再存一次另外的变量
		nt_setTask(DEBUG_TASKVALUE, myNewCancel);
	end;
	
	tl_settaskstate(4, myCancel);
	
	if myCancel<=254 then
		Msg2Player("Bạn nhận được <color=green>1 cơ hội hủy bỏ nhiệm vụ<color>!");
	end;

	WriteLog(" [Ghi nhớ nhận phần thưởng]"..
			 date(" [%ynăm%mtháng%dngày%Hgiờ%Mphút%Sgiây]")..
			 " [Tài khoản]"..GetAccount()..
			 " [Nhân vật]"..GetName()..
			 "Bạn nhận được cơ hội hủy bỏ nhiệm vụ, hiện tại còn có thể cơ hội hủy <"..myCancel.."> lần.");
	
	tl_settaskcourse(3)	
	PayPlayerLinkAward();
	
	local nBeishu = greatnight_huang_event(4);
	local nTongValueGift = GetTaskTemp(TASKID_TONG_TASKLINKTEMP);
	if (nBeishu > 0) then
		nTongValueGift = floor(nTongValueGift / nBeishu);
	end;
	tongaward_tasklink(nTongValueGift);	--加上门派奖励
	Task_NewVersionAward()
end


-- 发给玩家链奖励、环奖励或者黄金装备
function PayPlayerLinkAward()

local myGolden = {2,6,11,16,21,22,26,31,39,40,42,46,51,54,56,60,61,67,71,76,81,87,92,94,96,101,106,107,115,119,121,122,126,132,136,144,145,146} -- 20 环奖励黄金装备的编号
local nGoldenID = 0

local myTaskTimes = tl_gettaskstate(1)
local myTaskLinks = tl_gettaskstate(2)
local myTaskLoops = tl_gettaskstate(3)

local nTotalTask = tl_counttasklinknum(1);

-- 设置任务完成次数排名
Ladder_NewLadder(10118, GetName(), nTotalTask, 1);

-- 在这里发予固定任务次数的奖励
tl_getlinkaward(Task_AwardLink, nTotalTask);

-- 越南版完成 8000 次任务不做任何处理
if (nTotalTask == 8000) then

--	nGoldenID = myGolden[random(getn(myGolden))]
	
--	-- 满 8000 次任务奖励 1E 金钱
--	Earn(100000000);
	
--	AddGoldItem( 0, nGoldenID )
	
--	WriteLog("[任务链奖励记录]"..date("[%y年%m月%d日%H时%M分]").."：账号"..GetAccount().."，角色"..GetName().."在任务链奖励中因为完成 8000 次任务得到了黄金装备一件，黄金装备编号为："..nGoldenID)
	
--	AddGlobalCountNews("公告：玩家 "..GetName().." 因为完成了 8000 次任务在野叟处得到了门派大黄金装备一件和剑侠币一亿两！！！", 3);
	
--	for i=1,3 do
--		Msg2Player("恭喜你！！因为你连续完成了 8000 次任务所以得到了一个极品奖励和一亿两剑侠币！！！");
--	end

	return
	
end

storm_ask2start(4, 1)	--Storm 开始挑战

end


--/////任务链的无法进行下去的 BUG 的修补/////

function _TaskLinkDebug()

	if (nt_getTask(1030)==0) and (tl_gettaskcourse()==1) then
		nt_setTask(1030,2);
		tl_savetalkvalue(1,2);
		tl_savetalkvalue(2,2);
		tl_savetalkvalue(3,2);
		tl_savetalkvalue(4,2);
		tl_savetalkvalue(5,2);
		tl_savetalkvalue(6,2);
	end

end


--  ////////////////////////////////////////////////
-- ///// 判断玩家是否刷取消机会的过程 /////////////
--////////////////////////////////////////////////

function _CancelTaskDebug()

local nOrgTask = GetTask(DEBUG_TASKVALUE);
local nDecTask = tl_gettaskstate(4);
local nDiff    = 0;

	if nOrgTask==nDecTask or nOrgTask==0 then
		return 1;
	else
		WriteLog(" [Bảng nhiệm vụ đã ghi nhớ sai]"..
				 date(" [%ynăm%mtháng%dngày%Hgiờ%Mphút%Sgiây]")..
				 " [Tài khoản]"..GetAccount()..
				 " [Nhân vật]"..GetName()..
				 "Cơ hội hủy bỏ không cân bằng, hiện tại cơ hội hủy bỏ còn <"..nDecTask.."> lần, phần cơ hội hủy bỏ còn <"..nOrgTask..">.");
		return 0;
	end;

end;

--  /////输出任务取消时的 LOG //////////////////////
-- ///// 传入的参数为任务次数和取消任务的机会 /////
--////////////////////////////////////////////////

function _WriteCancelLog(nType, nTime, nCancel)

	if nType==1 then
		WriteLog(" [Hủy bỏ kỷ lục nhiệm vụ liên tiếp]"..date(" [%y năm %m tháng %d ngày  %H giờ %M phút]")..": Tài khoản"..GetAccount()..", nhân vật"..GetName().."Tại nhiệm vụ thứ "..nTime.."Hủy bỏ cơ hội còn dư "..nCancel.."giờ hủy bỏ một lần nhiệm vụ.");
	else
		WriteLog(" [Hủy bỏ kỷ lục nhiệm vụ liên tiếp]"..date(" [%y năm %m tháng %d ngày  %H giờ %M phút]")..": Tài khoản"..GetAccount()..", nhân vật"..GetName().."Tại nhiệm vụ thứ "..nTime.." dùng 100 tấm sơn Hà Xã Tắc hủy bỏ nhiệm vụ.");
	end;

end;

