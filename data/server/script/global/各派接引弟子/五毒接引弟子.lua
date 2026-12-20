-- 各门派接引弟子脚本　五毒
-- By: Dan_Deng(2003-10-27)
-- Update: Dan_Deng(2004-05-25) 体服技能全开修改（调用外部文件方式）
Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\education\\knowmagic.lua")
Include("\\script\\global\\skills_table.lua")
Include("\\script\\global\\map_helper.lua")
Include( "\\script\\missions\\freshman_match\\head.lua" )
npc_name = "Ngũ Độc Tản Nhân"

function default_talk()
	player_Faction = GetFaction()
	Uworld1000 = nt_getTask(1000)
	if (( Uworld1000 == 240 ) or ( Uworld1000 == 250 )) and ( GetLastFactionNumber() == 3 ) then
			nt_setTask(1000,250)
			Talk(1,"Uworld1000_jiaoyuwudu","Ngươi đã là đệ tử của bổn giáo, không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện.")
	elseif (player_Faction == "cuiyan") then
		Talk(1,"","Tiểu mỹ nữ! Đến thăm ca ca này ư? Cho ta thơm một cái nào! Hi hi!")
	elseif (player_Faction == "emei") then				
		Talk(1,"","Ni cô thúi! Thật là xui xẻo! Cứ đi đi lại lại! Phì phì phì!Đại cát đại lợi!")
	elseif (player_Faction == "tangmen") then
		Talk(1,"","Đừng tưởng Phi đao của các ngươi là đệ nhất thiên hạ,độc thuật của bổn bang vô hình vô ảnh, giết người trong nháy mắt")
	elseif (player_Faction == "wudu") then
		Say("Nghe nói trên núi vừa xuất hiện một đôi nam thanh nữ tú,ngươi vội vàng đến xem hả? Hê! Hê! Hê!",4,"Ha! Ha! Cảm phiền đưa tại hạ đi một chuyến!/return_yes","Tìm hiểu khu vực luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Chưa cần! Ta còn việc phải làm!/no")
	elseif (player_Faction == "tianwang") then
		Talk(1,"","Đối đầu với Đại Kim sẽ chẳng ích lợi gì đâu! Sớm muộn gì Kim quốc cũng bình định Trung Nguyên, lúc đó các ngươi hối hận cũng muộn rồi!")
	elseif (player_Faction == "shaolin") then
		Talk(1,"","Bọn đầu trọc các ngươi thân ở Kim Quốc nhưng hồn lại hướng về Nam triều! Nếu để lọt vào tay ta thì các ngươi một manh giáp cũng không còn! Ha! Ha! Ha!")
	elseif (player_Faction == "wudang") then
		Talk(1,"","Võ Đang đại hiệp lại muốn chỉ giáo cho tại hạ ư? Thật là nực cười!")
	elseif (player_Faction == "kunlun") then
		Talk(1,"","Bọn các ngươi quả là không biết nhìn thời thế! Dựa vào sức các ngươi mà cũng đòi chống đối với Đại kim ư?")
	elseif (player_Faction == "tianren") then
		Talk(1,"","Chúng ta lưỡng phái liên minh, Nam công Bắc kích, sang sơn hoa lệ này sớm muộn gì cũng thuộc về chúng ta thôi! Ha! Ha! Ha!")
	elseif (player_Faction == "gaibang") then
		Talk(1,"","Ăn mày thúi! Đi đi! Đừng có làm bẩn áo của đại gia!")
	elseif (nt_getTask(75) == 255) then		-- 学了野球拳的，不允许再入门派
		Talk(1,"","Tự học khổ luyện! Tiền đồ rất sáng lạn! Tại hạ vô cùng khâm phục!")
	else						-- 只要不属于10个门派，不再单独检测“无门派”
		UTask_wu = nt_getTask(10)
--		if (GetSeries() == 1) and (GetCamp() == 4) and (GetLevel() >= 50) and (UTask_wu < 5*256) and (nt_getTask(2) == 70*256) then		-- 转门派任务启动
--			Say("五毒散人：你唐门暗器怎及我毒药盅术之吵，何况唐仇傲慢不群，无礼当洒脱，将来定会被大金铁骑教训。你不如趁早改投我教，将来大金平定中原之时还可分一杯羹。",2,"散人之言有理，我想改投五毒教/defection_get","懒得理你/no")
		if ((UTask_wu > 5*256) and (UTask_wu < 10*256)) then		-- 入门任务中
			Talk(1,"","Chỉ cần hoàn thành nhiệm vụ nhập môn,ngươi sẽ vinh quang trở thành đệ tử của bổn phái")
		elseif (UTask_wu >= 70*256) and (player_Faction ~= "wudu") then					--已经出师
			Say("Lâu lắm không gặp! Xem ra dạo này ngươi đã khá hơn trước nhiều",3,"Tìm hiểu sở trường luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Kết thúc đối thoại/no")
		else
			Talk(1,"enroll_select","Ngũ Độc giáo hiện nay đang lúc hưng thịnh, lại liên kết với Thiên Nhẫn giáo hỗ trợ Đại Kim nam hạ! Ngày sau vinh hoa phú quý sẽ cùng hưởng!")
		end
	end
end;

function defection_get()
	Talk(1,"","Ha! Ha! Ha! Quả nhiên là tuấn kiệt thức thời!Ngươi chỉ cần đến gặp lão già Đường Cừu xin ly giáo sau đó đến gặp giáo chủ Hắc Diện Lang Quân của ta để báo danh là có thể nhập môn")
	nt_setTask(10,5*256+10)
	Msg2Player("Muốn gia nhập Ngũ Độc giáo, chỉ cần xin phép Đường Cừu, sau đó đến gặp Hắc Diện Lang Quân báo danh!")
	AddNote("Muốn gia nhập Ngũ Độc giáo, chỉ cần xin phép Đường Cừu, sau đó đến gặp Hắc Diện Lang Quân báo danh!")
end

function enroll_select()
	UTask_wu = nt_getTask(10)
	UTask_tm = nt_getTask(2)
	if ((UTask_tm > 5*256) and (UTask_tm < 10*256)) then		-- 已接了唐门入门任务
		Talk(1,"","Ngươi không muốn gia nhập thì biến khỏi đây đi! Hừm! Hao cả nửa ngày nước bọt của ta")
	elseif (GetSeries() == 1) and (GetCamp() == 0) and (UTask_tm < 5*256) and (UTask_wu < 5*256) then		--木系、未入唐门五毒
		if (GetLevel() >= 10) then						--等级达到十级
			Say("Sao hả? Có muốn gia nhập bổn giáo không?", 3, "Gia nhập Ngũ Độc Giáo/go", "Để ta suy nghĩ kỹ lại xem/no","Tìm hiểu tinh hoa võ nghệ các môn phái/Uworld1000_knowmagic")
		else
			Talk(1,"","Căn bản của ngươi còn kém lắm! Hãy đi luyện tập thêm, bao giờ đến cấp 10 lại đến tìm ta!")
		end
	end		-- 不是木系的就不再多说话了。
end;

function go()
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 240 ) or ( Uworld1000 == 250 ) then
		nt_setTask(1000,260)
	end
	SetRevPos(183,70)		  			--设置重生点
	nt_setTask(10,10*256)				-- 直接入门
	SetFaction("wudu")       			--玩家加入峨嵋派
	SetCamp(2)
	SetCurCamp(2)
	SetRank(49)
	nt_setTask(137,70)
	SetLastFactionNumber(3)
-- 直接处理流程
--	nt_setTask(10,80*256)
--	SetRank(80)
--	Msg2Player("欢迎你加入五毒教，测试中直接学会本门所有技能。")
	add_wu(GetLevel())			-- 调用skills_table.lua中的函数，参数为学到多少级技能。
-- 结束
	Msg2Player("Hoan nghênh bạn Gia nhập Ngũ Độc giáo, trở thành Ngũ Độc Đồng Tử! Học được Độc Sa Chưởng, Huyết Đao Độc Sát.")
	AddNote("Gia nhập Ngũ Độc giáo, trở thành Ngũ Độc Đồng Tử.")
	Msg2Faction("wudu",GetName().."từ hôm nay gia nhập Ngũ Độc giáo, xin bái kiến các vị huynh tỷ. Mong các vị quan tâm chỉ giáo!",GetName())
---off--	NewWorld(183, 1746, 2673)			--把玩家传送到门派入口

end;

function return_yes()
	NewWorld(183, 1746, 2673)			--把玩家传送到门派入口
end;

function wu_check_yes()					-- 按技能确定任务变量的检查。。。尚未相应更新
	if (GetSeries() ~= 2) then
		Talk(1,"","Ngũ hành của ngươi khác hệ Mộc với bọn ta!  Đến đây làm gì? Hãy lên diễn đàn học hỏi đi!")
	elseif (HaveMagic(91) >= 0) then		-- 做完了50级任务,佛光普照
		nt_setTask(1,60*256)
		Talk(1,"","Ta đã phục hồi lại trạng thái nhiệm vụ của ngươi! Bây giờ ngươi có thể đi nhận nhiệm vụ xuất sư ")
	elseif (HaveMagic(88) >= 0) then		-- 做完了40级任务,不灭不绝
		nt_setTask(1,50*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 40.")
	elseif (HaveMagic(85) >= 0) then		-- 做完了30级任务,一叶知秋
		nt_setTask(1,40*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 30.")
	elseif (HaveMagic(82) >= 0) then		-- 做完了20级任务,四象同归
		nt_setTask(1,30*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 20.")
	elseif (HaveMagic(77) >= 0) then		-- 做完了10级任务,峨眉剑法
		nt_setTask(1,20*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 10.")
	else
		nt_setTask(1,10*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể nhận nhiệm vụ cấp 10.")
	end
end;

function em_check_no()
	Say("Nghe nói trên núi vừa xuất hiện một đôi nam thanh nữ tú,ngươi vội vàng đến xem hả? Hê! Hê! Hê!",2,"Ha! Ha! Cảm phiền đưa tại hạ đi một chuyến!/return_yes","Chưa cần! Ta còn việc phải làm!/no")
end

function Uworld1000_jiaoyuwudu()
	nt_setTask(1000,260)
	Msg2Player("Đệ tử tiếp dẫn Ngũ Độc bảo bạn đã là đệ tử của môn pahí, có thể trực tiếp đi gặp Long Ngũ nói chuyện.")
end

function no()
end;
