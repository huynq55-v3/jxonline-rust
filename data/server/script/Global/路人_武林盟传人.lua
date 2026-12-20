--提供福缘领取的NPC
--2004.8.5

Include( "\\script\\global\\fuyuan.lua" )
Include("\\script\\task\\newtask\\education\\jiaoyutasknpc.lua") 
Include("\\script\\task\\newtask\\newtask_head.lua")
--Include("\\script\\event\\storm\\award_npc.lua")	--Storm
Include("\\script\\event\\mid_autumn\\autumn_portal.lua")
Include("\\script\\event\\tongwar\\head.lua")
Include("\\script\\task\\system\\task_string.lua")
Include([[\script\missions\chrismas\ch_head.lua]]);--
--	2007年春节活动
Include([[\script\event\springfestival07\head.lua]]);
--武林令活动
Include( "\\script\\event\\wulinling\\wulinling.lua" )
Include( "\\script\\event\\nanfangjiefangri\\event.lua" )
Include("\\script\\event\\tongwar\\head.lua");
--dinhhq_20110124:Vip acc 2011
Include("\\script\\vng_event\\vip_account_2011\\npc\\volamtruyennhan.lua")

function main()
	
	-- 凡是涉及到活动的武林盟传人对话皆插入到此数组 -- 佩雷斯 2006/03/20
	local aryTalk  = {};
	local ndate = tonumber(GetLocalDate("%Y%m%d%H"));
	local Uworld1000 = nt_getTask(1000);
	
	tinsert(aryTalk, "<dec><npc>Thời thế loạn lạc, chư vị nên giữ đạo chính phái, tạo phúc chúng sinh. Có thế mới hi vọng trở thành một đại hiệp được mọi người ngưỡng mộ.");
	--dinhhq_20110124:Vip acc 2011
	tbVNG_VipAcc2011_VLTN:addDialog(aryTalk)
	
	if ndate >= 2007042800 and ndate <= 2007051324 then
	tinsert(aryTalk,"Hoạt động 30-4 và Quốc tế lao động/nanfangjiefangri_main");
	end
	if (not FALSE(tongwar_checkinphase())) then
		tinsert(aryTalk, "Võ Lâm Đệ Nhất Bang/tongWar_Start");
	end;
	
	--tinsert(aryTalk, "Đi danh nhân đường/honor_hall_enter");
	
	--tinsert(aryTalk, "Đi Minh Nguyệt trấn/autumn_enter");
	
	tinsert(aryTalk, "Nhận điểm phúc duyên của  bạn/OnGain_Self");

	if( GetTeamSize() > 1 ) then
		tinsert(aryTalk, "Nhận điểm phúc duyên của tất cả thành viên trong nhóm/OnGain_Team");
	end;
	
	tinsert(aryTalk, "Nhận điểm danh vọng (chơi nhiều giờ) /W33_prise");
	
	tinsert(aryTalk, "Thời gian tích lũy đổi điểm phúc duyên/OnQueryTime");
	
	tinsert(aryTalk, "Liên quan đến phúc duyên/OnAbout");
	
	tinsert(aryTalk, "Hủy bỏ /OnCancel");
	
	if ( Uworld1000 ==340 ) or ( Uworld1000 == 350 ) then
		education_wulinmengchuanren();
		return
	end;
	
	CreateTaskSay(aryTalk);
	
	
end

--领取玩家本人的福缘点数
function OnGain_Self()
	if( IsCharged() ~= 1 ) then
		Say( "Ngươi chưa nạp thẻ, nạp xong  hãy đến tìm ta!", 0 );
		return
	end
	if (GetTiredDegree() == 2) then
		Say( "Bạn đã bước vào giai đoạn mệt mỏi! không thể nhận điểm phúc duyên. Xin hãy nghỉ ngơi, giữ gìn sức khỏe!", 0 );
		return
	end;
	if( GetTask( TASKID_FY_START_ONLINE_TIME ) == 0 ) then
		Say( "Các hạ mới ra giang hồ, ta có chút lễ vật, xin nhận lấy!", 0 );
		FuYuan_Start();
		FuYuan_Add( 2 );
		return
	end
	local nResult = FuYuan_Gain();
	if( nResult == 0 ) then
		Say( "Ngươi phiêu bạt giang hồ còn chưa đủ, học hỏi nhiều thêm rồi đến tìm ta!", 0 );
	elseif( nResult == 1 ) then
		Say( "Ngươi phiêu bạt giang hồ đã lâu, công lao đã nhiều, đây là phần thưởng ngươi đáng được nhận! Đừng bỏ lỡ!", 0 );
	end
end

--领取玩家队伍所有成员的福缘点数
function OnGain_Team()
	if( IsCharged() ~= 1 ) then
		Say( "Ngươi chưa nạp thẻ, nạp xong  hãy đến tìm ta!", 0 );
		return
	end
	if (GetTiredDegree() == 2) then
		Say( "Bạn đã bước vào giai đoạn mệt mỏi! không thể nhận điểm phúc duyên. Xin hãy nghỉ ngơi, giữ gìn sức khỏe!", 0 );
		return
	end;
	if( GetTask( TASKID_FY_START_ONLINE_TIME ) == 0 ) then
		Say( "Các hạ mới ra giang hồ, ta có chút lễ vật, xin nhận lấy!", 0 );
		FuYuan_Start();
		FuYuan_Add( 2 );
		return
	end
	local nPreservedPlayerIndex = PlayerIndex;
	local nMemCount = GetTeamSize();
	local bAllUnavailable = 1;
	for i = 1, nMemCount do
		PlayerIndex = GetTeamMember( i );
		if( FuYuan_Gain() == 1 ) then
			bAllUnavailable = 0;
		end		
	end
	PlayerIndex = nPreservedPlayerIndex;
	if( bAllUnavailable == 0 ) then
		Say( "Ngươi phiêu bạt giang hồ đã lâu, công lao đã nhiều, đây là phần thưởng ngươi đáng được nhận! Đừng bỏ lỡ!", 0 );
	else
		Say( "Ngươi phiêu bạt giang hồ còn chưa đủ, học hỏi nhiều thêm rồi đến tìm ta!", 0 );
	end
end

--查询当前可换取福缘的累积在线时间
function OnQueryTime()
	if( IsCharged() ~= 1 ) then
		Say( "Ngươi chưa nạp thẻ, nạp xong  hãy đến tìm ta!", 0 );
		return
	end
	if( GetTask( TASKID_FY_START_ONLINE_TIME ) == 0 ) then
		Say( "Các hạ mới ra giang hồ, ta có chút lễ vật, xin nhận lấy!", 0 );
		FuYuan_Start();
		FuYuan_Add( 2 );
		return
	end
	local nFYTotalTime, FYValidTime = FuYuan_GetDepositTime();
	Say( "<#> Từ điểm phúc duyên lần trước nhận được, tổng cộng bạn tích lũy được <color=yellow>"..timeToString( nFYTotalTime ).."<#> <color> thời gian Online", 0 );
end

--关于福缘
function OnAbout()
	Talk( 3, "", "Số điểm phúc duyên: Thông qua tích lũy thời gian Online sẽ đổi lấy một số điểm ảo, có thể dùng để đổi các loại vật phẩm đặc biệt  ở Thần bí Thương Nhân Liễu ất(Tương Dương) .", "Đổi phúc duyên: Sau khi online > 2 giờ, đến Võ Lâm Truyền Nhân ở các Đại thành thị để đổi. Nếu 1 ngày đổi phúc duyên thành công 2 lần, sẽ nhận được phần thưởng. Nếu Online < 4 giờ, mỗi giờ đổi được 1 điểm. Sau đó, mỗi 2 giờ đổi được 1 điểm. Thành viên trong đội có thể nhận điểm giúp cho cả đội.", "Hạn chế: khi ngồi tù và luyện công trên Đào hoa đảo sẽ không tính vào thời gian tích lũy đổi điểm phúc duyên. ở gian đoạn mệt mỏi không thể nhận điểm phúc duyên." );
end


function W33_prise()				-- 在线时间送声望任务

Uworld33 = GetTask(33)

if (GetGameTime() - Uworld33 >= 43200) then

	SetTask(33,GetGameTime())
	Talk(1,"","Võ lâm truyền nhân: Nỗ lực của ngươi ta đều nhìn thấy! Tiền đồ sáng lạn không xa! Tiếp tục cố gắng nhé!")
	i = random(0,99)
	if (i < 19) then			-- 19%
		AddRepute(1)
		Msg2Player("Bạn được tăng 1 điểm danh vọng.")
	elseif (i < 36) then		-- 17%
		AddRepute(2)
		Msg2Player("Bạn được tăng 2 điểm danh vọng.")
	elseif (i < 51) then		-- 15%
		AddRepute(3)
		Msg2Player("Bạn được tăng 3 điểm danh vọng.")
	elseif (i < 64) then		-- 13%
		AddRepute(4)
		Msg2Player("Bạn được tăng 4 điểm danh vọng.")
	elseif (i < 75) then		-- 11%
		AddRepute(5)
		Msg2Player("Bạn được tăng 5 điểm danh vọng.")
	elseif (i < 84) then		-- 9%
		AddRepute(6)
		Msg2Player("Bạn được tăng 6 điểm danh vọng.")
	elseif (i < 91) then		-- 7%
		AddRepute(7)
		Msg2Player("Bạn được tăng 7 điểm danh vọng.")
	elseif (i < 96) then		-- 5%
		AddRepute(8)
		Msg2Player("Bạn được tăng 8 điểm danh vọng.")
	elseif (i < 99) then		-- 3%
		AddRepute(9)
		Msg2Player("Bạn được tăng 9 điểm danh vọng.")
	else							-- 1% (i = 99)
		AddRepute(10)
		Msg2Player("Bạn được tăng 10 điểm danh vọng.")
	end

else

	Say("Võ lâm truyền nhân: Điều kiện của ngươi hiện nay không đủ để nhận điểm danh vọng. Vì lý tưởng của mình, hãy cố lên!",0)

end

end



--取消
function OnCancel()
end

function timeToString( time )
	local nHour = floor( time / 3600 );
	local nMinute = mod( floor( time / 60 ), 60 );
	local nSecond = mod( time, 60 );
	return nHour.."<#> giờ "..nMinute.."<#> phút "..nSecond.."<#> giây ";	
end

function honor_hall_enter()
    NewWorld(897, 1553, 3329);
end