
---------------------------------------------------------------------------------
--  严重声明：此文件不抽字符串
---------------------------------------------------------------------------------

-- 礼官脚本
-- Li_Xin 2004-8-17
--Include( "\\script\\global\\中秋活动.lua" )

--TASKID_HOLIDAY_GIFT_DATE = 160;				-- 任务变量ID of 玩家最后一次领取节日礼物时间
--TASKTMPID_HOLIDAY_GIFT_DATE = 160;			-- 临时任务变量ID of 玩家最后一次领取节日礼物时间
Include( "\\script\\event\\eventhead.lua" )
Include("\\script\\event\\maincity\\event.lua")	-- 主城奖励
Include("\\script\\event\\superplayeract2007\\event.lua")----超级玩家活动
Include("\\script\\event\\great_night\\event.lua")	-- 辉煌之夜
Include("\\script\\misc\\ex_goldequp_coin.lua");	-- 兑换黄金装备金牌
Include("\\script\\event\\jiefang_jieri\\201004\\main.lua");
Include("\\script\\event\\jiefang_jieri\\201004\\refining_iron\\Npc.lua") -- 炼金活动


-- 越南0904解放活动
--Include("\\script\\event\\jiefang_jieri\\200904\\zhanshenzhujiu\\jiu_hecheng.lua");
--Include("\\script\\event\\jiefang_jieri\\200904\\jinnangshijian\\jinnangshijian.lua");
--Include("\\script\\event\\jiefang_jieri\\200904\\denggao\\denggao.lua");
--Include("\\script\\event\\jiefang_jieri\\200904\\shuizei\\shuizei.lua");
--Include("\\script\\event\\jiefang_jieri\\200904\\taskctrl.lua");

Include("\\script\\event\\guoqing_jieri\\200908\\compose.lua")
Include("\\script\\event\\other\\jilixinwanjia\\200908\\npcdailog.lua")

-- 越南0905生日活动
--Include("\\script\\event\\birthday_jieri\\200905\\npc\\npc_liguan_dailog.lua");
Include("\\script\\misc\\vngpromotion\\ipbonus\\ipbonus_2_npc.lua");

Include("\\script\\activitysys\\g_activity.lua")
Include("\\script\\dailogsys\\g_dialog.lua")
Include("\\script\\activitysys\\playerfunlib.lua")

Include("\\script\\activitysys\\npcfunlib.lua")

Include("\\script\\task\\killmonster\\killmonster.lua")
Include("\\script\\misc\\eventsys\\type\\npc.lua")

--tinhpn 20100817: Online Award
Include("\\script\\bonus_onlinetime\\head.lua")
Include("\\script\\bonus_onlinetime\\func_onlineaward.lua")
Include("\\script\\vonghoa\\exchangitem\\exchangeitem.lua")
Include("\\script\\vonghoa\\item\\head.lua")
Include("\\script\\traogiaithdnb\\thdnb7.lua");--20100908 haint code function trao giai thdnb
Include("\\script\\baoruongthanbi\\dialogmain.lua")
Include("\\script\\vlkh\\vlkh1.lua")

--tinhpn 20101022: Event Thang 10
Include("\\script\\vng_event\\201010\\head.lua")
Include("\\script\\vng_event\\compensate.lua")
Include("\\script\\vng_event\\traogiai\\vldnb2010\\vlbnb.lua")

--[DinhHQ]
	--[20110107]:trao giai Phuong Anh Hao thang 12 2010
	Include("\\script\\vng_event\\traogiai\\pah_12_2010\\head.lua")
	--[20110124]:Vip account 2011
	Include("\\script\\vng_event\\vip_account_2011\\npc\\lequan.lua")
	--[20110216]:THDNB8
	Include("\\script\\vng_event\\20110215_THDNB8\\vng_thdnb8_award.lua")
	--[20110225]: 8/3/2011
	Include("\\script\\vng_event\\20110225_8_thang_3\\npc\\lequan.lua")
	--[20110311]: NPAH thang 02 2011
	Include("\\script\\vng_event\\20110215_THDNB8\\vng_npah0211.lua")
	
	Include("\\script\\vng_event\\traogiai\\NPAH\\vng_ToolAward.lua")
--tinhpn 20110223:Reset pass ruong
Include("\\script\\vng_feature\\resetbox.lua")
Include("\\script\\vng_event\\traogiai\\vlmc2011\\vlmc2011_main.lua")

function main()
	

	local nCurDate = tonumber(GetLocalDate("%Y%m%d%H%M"))
	local nNpcIndex = GetLastDiagNpc();
	local szNpcName = GetNpcName(nNpcIndex)
	if NpcName2Replace then
		szNpcName = NpcName2Replace(szNpcName)
	end

	local tbDailog = DailogClass:new(szNpcName)
	EventSys:GetType("AddNpcOption"):OnEvent(szNpcName, tbDailog, nNpcIndex)
--[DinhHQ]
	--[20110107]:Nhận thưởng giải đấu Phương Anh Hào
	--	tbPAH122010_Head:addDialog(tbDailog)
	--[20110124]:Vip account 2011
	tbVNG_VipAcc2011_LeQuan:addDialog(tbDailog)
	--[20110216]:THDNB8
	tbVNG_THDNB8:AddDialog(tbDailog)
	--[20110225]: 8/3/2011
	tbVNGWD2011_LeQuan:AddDialog(tbDailog)
	--[20110311]: NPAH thang 02 2011
	tbVNG_NPAH0211:AddDialog(tbDailog)
	--Trao vòng hào quang VLMC2011 - Modified by DinhHQ - 20110523
	tbVLMC2011_Tittle:AddDialog(tbDailog)
	tbVngToolAward:AddDialog(tbDailog)	
	G_ACTIVITY:OnMessage("ClickNpc", tbDailog, nNpcIndex)
	--弹出对话框
	tbDailog:AddOptEntry("Đêm Huy Hoàng", onGreat_Night)
--	tbDailog:AddOptEntry("Tham gia hoạt động Bảo Rương Thần Bí", BRTB_Dialog_main)
--	tbDailog:AddOptEntry("Nhận thưởng Chung Kết Võ Lâm Đệ Nhất Bang", GetBonusVLDNB2010_main)
--	tbDailog:AddOptEntry("Nhận lại Tiền Đồng", Compensate_main)
--	if (VH_ActiveDay()==1) then
--		tbDailog:AddOptEntry("Ta đến đổi vật phẩm event tháng 8", ExChangeItem_main)
--	end
	tbDailog:AddOptEntry("Mở Pass Rương", ResetBox.ShowDialog, {ResetBox})
	
	--tinhpn 20101022: Event Thang 10
--	if (Event201010:IsActive() == 1) then
--		tbDailog:AddOptEntry("Đổi thưởng hoạt động tháng 10", Event201010.ShowDialog, {Event201010}) 	
--	end
	
	if IsIPBonus() then
		tbDailog:AddOptEntry("Hỗ trợ cho máy sử dụng CSM", IpBonus)
	end
	
	--tinhpn 20100817: Online Award
--	if (OnlineAward_StartDate() ~= 0 and OnlineAward_Check_TransferLife() ~= 0) then
--		tbDailog:AddOptEntry("Tham gia online nhận thưởng", OnlineAward); 
--	end
	
	local ncity = gb_GetTask("MAINCITYCFG", 1);
	local nCurMapID = SubWorldIdx2ID(SubWorld);
	if (ncity >= 1 and ncity <= 7 and nCurMapID == TB_MAINCITY_CITYWAR_T[ncity][2]) then
		tbDailog:AddOptEntry("Nhận phần thưởng dành cho Thái Thú", maincity_award_entry)	
	end
	if tbJILIWanJia0908:IsActDate() then
		tbDailog:AddOptEntry("Hoạt động kích tân thủ", tbJILIWanJia0908.DailogMain, {tbJILIWanJia0908} )
	end
		
		
	if FreedomEvent2010:IsActive1() == 1 then
		tbDailog:AddOptEntry("Đạo cụ tấm áo chiến sỹ", FreedomEvent2010.LiGuanEventItemDlg, {FreedomEvent2010}) 	
	end
	
	if tbRefiningIron:CheckCondition() == 1 then
		tbDailog:AddOptEntry("Hoạt động tôi luyện thép", tbRefiningIron.NpcTalk, {tbRefiningIron}) 	
	end
	
	tbDailog:Show()
end

function jiefang0904_act()
	Say("Lễ Quan: Hiện đang trong thời gian diễn ra hoạt động chào mừng ngày giải phóng,bà con đang náo nức ăn mừng chiến thắng, đại hiệp có muốn tham gia không nào?", 6, 
			"Ta đến nhận cẩm nang sự kiện/jf0904_getjinnangshijian",
			format("Hoạt động rượu mừng chiến thắng/#tbJiefang0904_jiu:OnDailogMain()"),
			"Hoạt động chinh phục đỉnh FanXiPan/about_denggao",
			"Hoạt động Oanh Liệt Thiên Thu/about_shuizei",
			"Hoạt động Tiêu Diệt Thủy Tặc/about_shuizei",
			"Ta chỉ đến xem!/OnCancel");
end

Include([[\script\event\menglan_2006\menglan_2006.lua]]);
function v_menglanjie()
	Say("Quý hóa! Quý hóa! Ta thay mặt Phương trượng Thiếu Lâm cảm ơn và chúc phúc cho ngươi!", 7, 
		"Ta muốn dâng tặng vòng Kim Liên Hoa/#v_mljaward(1)",
		"Ta muốn dâng tặng vòng Mộc Liên Hoa/#v_mljaward(2)",
		"Ta muốn dâng tặng vòng Thủy Liên Hoa/#v_mljaward(3)",
		"Ta muốn dâng tặng vòng Hỏa Liên Hoa/#v_mljaward(4)",
		"Ta muốn dâng tặng vòng Thổ Liên Hoa/#v_mljaward(5)",
		"Ta muốn dâng tặng vòng Liên Hoa, mỗi hệ một cái./v_mljaward_all",
		"Chỉ là hiếu kỳ ghé qua xem thôi!/OnCancel"
	);
end;

function v_mljaward(nIdx)
	if (CalcEquiproomItemCount(6,1,tab_NPCIdx[nIdx][1] + 5,-1) < 1) then
		Say("Ngươi chẳng phải muốn dâng tặng "..tab_NPCIdx[nIdx][2].." sao? Hình như ngươi không mang theo "..tab_NPCIdx[nIdx][2].."!", 1, "Để ta đi chuẩn bị đã!/OnCancel")
		return
	end;
	
	local nCount = GetTask(tab_NPCIdx[nIdx][3]);
	if (nCount >= SIMGER_LIMIT) then
		Say("Ngươi đã dâng tặng đủ số "..tab_NPCIdx[nIdx][2].." này rồi! Hãy dâng tặng loại khác đi!", 0);
		return
	end;
	
	ConsumeEquiproomItem(1, 6, 1, tab_NPCIdx[nIdx][1] + 5, -1);
	SetTask(tab_NPCIdx[nIdx][3], nCount + 1);
	AddOwnExp(500000);
	Say("Quý hóa quá! Đây là chút tâm ý mà Phương trượng Thiếu Lâm và chưởng môn Nga Mi gởi tặng ngươi.", 1, "Nhận lấy lễ vật./OnCancel");
	Msg2Player("Bạn nhận được <color=yellow>500000<color> điểm kinh nghiệm.");
end;

function v_mljaward_all()
	for i = 1, getn(tab_NPCIdx) do
		if (CalcEquiproomItemCount(6,1,tab_NPCIdx[i][1] + 5,-1) < 1) then
			Say("Ngươi chẳng phải muốn dâng tặng "..tab_NPCIdx[i][2].." sao? Hình như ngươi không mang theo "..tab_NPCIdx[i][2].."!", 1, "Để ta đi chuẩn bị đã!/OnCancel")
			return
		end;
	end;
	
	local nCount = GetTask(TK_LOTUS_ALL);
	if (nCount >= TOGETHER_LIMIT) then
		Say("Thật cám ơn ngươi! Nhưng 12 Bao lì xì của ta đã tặng ngươi hết rồi.", 0);
		return
	end;
	
	for i = 1, getn(tab_NPCIdx) do
		ConsumeEquiproomItem(1, 6, 1, tab_NPCIdx[i][1] + 5, -1);
	end;
	SetTask(TK_LOTUS_ALL, nCount + 1);
	
	AddOwnExp(1000000);
	AddItem(6, 1, 1136, 1, 0, 0, 0); --加一个大风包；
	Say("Quý hóa quá! Đây là chút tâm ý mà Phương trượng Thiếu Lâm và chưởng môn Nga Mi gởi tặng ngươi.", 1, "Nhận lấy lễ vật./OnCancel");
	Msg2Player("Bạn nhận được <color=yellow>1000000<color> điểm kinh nghiệm và 1 <color=yellow>Bao lì xì<color>");
end;

-- 节日列表
aryHoliday = {	-- 节日时间, 符合节日时间所调函数名, 重复领礼品的提示文本 
				{ 20040822, onHoliday_QiXi, "Cảnh đẹp trời trong! Hai bạn sao không đi chơi lễ, còn ở lại đây làm gì?" }
				-- 其它节日
			 };
	
function valentineGift()
	if (GetBit(GetTask(67),24) == 1) then
		if (GetBit(GetTask(1313),1) ~= 1) then
			SetTask(1313, SetBit(GetTask(1313), 1, 1))
			Talk(1, "", "<#> Hôm nay là một ngày hạnh phúc cho những đôi lương duyên! Ta có món quà này tặng cho những ai đã kết hôn! Chúc các vị 'Bách niên giai lão' ")
			-- 送2个“心心相印符”
			for i = 1, 2 do
				AddItem( 6, 1, 18, 1, 0, 0 ,0);
			end
			Msg2Player( "<#>Bạn nhận được 2 Tâm Tâm Tương ánh phù!" );
			-- 送9朵“玫瑰花”
			for i = 1, 9 do
				AddItem( 6, 0, 20, 1, 0, 0 ,0);
			end	
			Msg2Player( "<#>Bạn nhận được  9 bông hoa hồng!" );
			-- 50级以上玩家加送1个“天山玉露”
			if( GetLevel() >= 50 ) then
				AddItem(6, 1, 72, 1, 0, 0, 0);
				Msg2Player( "<#>Bạn nhận được một bình Thiên Sơn Bảo Lộ!" );
			end
		else
			Talk(1, "", "<#> Ngươi chẳng phải đã nhận quà rồi sao? Nhường cho người khác với chứ!")
		end
	else
		Talk(1, "", "<#> Ngươi chưa kết hôn, không thể nhận được quà!")
	end
end		 	
---------------- 取消 ----------------------------------------
function OnCancel()
end

function LiguanLog(object)
	WriteLog(date("%H%M%S") .. ": Tài khoản:" .. GetAccount() .. ", nhân vật:" .. GetName() .. "," .. object);
end
