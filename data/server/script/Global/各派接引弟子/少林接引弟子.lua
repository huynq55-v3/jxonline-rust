-- 各门派接引弟子脚本　少林
-- By: Dan_Deng(2003-10-27)
-- Update: Dan_Deng(2004-05-25) 体服技能全开修改（调用外部文件方式）
Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\education\\knowmagic.lua")
Include("\\script\\global\\skills_table.lua")
Include("\\script\\global\\map_helper.lua")
Include( "\\script\\missions\\freshman_match\\head.lua" )
npc_name = "Thiếu Lâm La Hán"

function default_talk()
	player_Faction = GetFaction()
	Uworld1000 = nt_getTask(1000)
	if (( Uworld1000 == 240 ) or ( Uworld1000 == 250 )) and ( GetLastFactionNumber() == 0 ) then
			nt_setTask(1000,250)
			Talk(1,"Uworld1000_jiaoyushaolin","Ngươi đã là đệ tử của bổn phái, không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện.")
	elseif (player_Faction == "cuiyan") then
		Talk(1,"","Quý môn lấy vũ luyện võ! Uyển chuyển mà tinh diệu! Tiểu tăng vô cùng bội phục!")
	elseif (player_Faction == "emei") then				
		Talk(1,"","Thanh Hiểu Sư Thái của quý phái tinh thông phật học, võ nghệ cao cường, tiểu tăng ngưỡng mộ đã lâu!")
	elseif (player_Faction == "tangmen") then
		Talk(1,"","Nghe nói từ Đường môn đổi ám khí thành minh khí, hạ thủ xuất thần! Tại hạ rất khâm phục!")
	elseif (player_Faction == "wudu") then
		Talk(1,"","Độc Môn của quý phái thiên hạ đều oán ghét! Bần tăng mạo muội khuyên các ngươi nên tu sửa Phật tập! Quay đầu là bờ!")
	elseif (player_Faction == "tianwang") then
		Talk(1,"","Nghe nói Kim quốc đang muốn tiêu diệt quý bang tận gốc! Xin các vị vô cùng thận trọng!")
	elseif (player_Faction == "shaolin") then
		Say("Sư đệ! Sư phụ lại phái đệ xuống núi ư?",4,"Vâng! Nhờ sư huynh đưa đệ về núi!/return_yes","Tìm hiểu khu vực luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Xin thay ta vấn an sư phụ /no")
	elseif (player_Faction == "wudang") then
		Talk(1,"","Xin chuyển lời hỏi thăm cuả bần tăng đến Đạo Nhất Chân Nhân! Có dịp sẽ đến để thỉnh giáo người!")
	elseif (player_Faction == "kunlun") then
		Talk(1,"","Người luyện võ kỵ nhất là hám danh và đố kị! A Di đà Phật!")
	elseif (player_Faction == "tianren") then
		Talk(1,"","Quý giáo tuy được Kim quốc bảo hộ, nhưng giang hồ có quy tắc của giang hồ. Không phải muốn làm gì thì làm.")
	elseif (player_Faction == "gaibang") then
		Talk(1,"","Dưới sự lãnh đạo của quý bang, dân chúng đã có những ngày yên bình hạnh phúc! Vạn lần bội phục! Bội phục!")
	elseif (nt_getTask(75) == 255) then		-- 学了野球拳的，不允许再入门派
		Talk(1,"","Tự học khổ luyện!  Tại hạ vô cùng bội phục! ")
	else						-- 只要不属于10个门派，不再单独检测“无门派”
		UTask_sl = nt_getTask(7)
--		if (GetSeries() == 0) and (GetCamp() == 4) and (GetLevel() >= 50) and (UTask_sl < 5*256) and (nt_getTask(3) == 70*256) then		-- 转门派任务启动
--			Say("少林罗汉：天下武功出少林，本派武功名门正宗，本寺七千弟子皆引以为傲。",2,"我想改投贵派学艺/defection_get","没兴趣/defection_no")
		if ((UTask_sl > 5*256) and (UTask_sl < 10*256)) then		-- 入门任务中
			Talk(1,"","Chỉ cần hoàn thành nhiệm vụ nhập môn là có thể trở thành huynh đệ tốt với chúng ta!")
		elseif (UTask_sl >= 70*256) and (player_Faction ~= "shaolin") then					--已经出师
			Say("Thì ra là huynh đệ đồng môn! Không biết dạo này thế nào?",3,"Tìm hiểu sở trường luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Kết thúc đối thoại/no")
		else
			Talk(1,"enroll_select","Thiếu lâm phái luôn được xem là Võ lâm đệ nhất môn phái, mệnh danh 'Thái sơn bắc đẩu' của Trung nguyên võ lâm")
		end
	end
end;

function defection_get()
	Talk(1,"","A di đà phật! Huynh chỉ cần thỉnh cầu quý bang Dương bang chủ để rời khỏi Thiên vương bang, rồi đến bẩm báo với Huyền Nhân phương trượng là có thể nhập đến tệ tự!")
	nt_setTask(7,5*256+10)
	Msg2Player("Chỉ cần thỉnh cầu Dương bang chủ để rời khỏi Thiên vương bang, rồi đến bẩm báo với Huyền Nhân phương trượng là có thể gia nhập Thiếu lâm!")
	AddNote("Chỉ cần thỉnh cầu Dương bang chủ để rời khỏi Thiên vương bang, rồi đến bẩm báo với Huyền Nhân phương trượng là có thể gia nhập Thiếu lâm!")
end

function defection_no()
	Talk(1,"","Võ nghệ bổn bang cũng có sở trường riêng không thua kém Thiếu Lâm! Ta nguyện trung thành với Dương bang chủ ")
end

function enroll_select()
	UTask_sl = nt_getTask(7)
	UTask_tw = nt_getTask(3)
	if ((UTask_tw > 5*256) and (UTask_tw < 10*256)) then		-- 已接了入门任务
		Talk(1,"","Thiên Vương bang đang là cái gai trong mắt Kim quốc! Ngươi chọn như thế chưa hẳn là tốt!")
	elseif (GetSeries() == 0) and (GetCamp() == 0) and (UTask_tw < 5*256) and (UTask_sl < 5*256) then		--金系、未入天王少林
		if ((GetLevel() >= 10) and (HaveMagic(29) == -1)) then						--等级达到十级（并且没学过“斩龙决”）
			Say("Thiếu Lâm không hổ danh là danh môn chính phái! Huynh đệ có muốn gia nhập không?", 3, "Gia nhập Thiếu Lâm phái/go", "Để ta suy nghĩ kỹ lại xem/no","Tìm hiểu tinh hoa võ nghệ các môn phái/Uworld1000_knowmagic")
		else
			Talk(1,"","Căn bản của ngươi còn kém lắm! Hãy đi luyện tập thêm, bao giờ đến cấp 10 lại đến tìm ta!")
		end
	end		-- 不是金系的就不再多说话了。
end;

function go()
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 240 ) or ( Uworld1000 == 250 ) then
		nt_setTask(1000,260)
	end
	SetRevPos(103,51)		  			--设置重生点
	nt_setTask(7,10*256)				-- 直接入门
	SetFaction("shaolin")       			--玩家加入门派
	SetCamp(1)
	SetCurCamp(1)
	SetRank(1)
	nt_setTask(137,67)
	SetLastFactionNumber(0)
-- 直接处理流程
--	nt_setTask(7,80*256)
--	SetRank(72)
--	Msg2Player("欢迎你加入少林派，测试中直接学会本门所有技能。")
	add_sl(GetLevel())			-- 调用skills_table.lua中的函数，参数为学到多少级技能。
-- 结束
	Msg2Player("Hoan nghênh bạn gia nhập Thiếu Lâm, trở thành Tảo Địa tăng! Học được Hàng Long Bất Vũ, Kim Cang Phục Ma ")
	AddNote("Gia Nhập Thiếu Lâm phái, trở thành Tảo Địa tăng.")
	Msg2Faction("shaolin",GetName().."từ hôm nay gia nhập Thiếu lâm, xin bái kiến các vị huynh đệ! Mong các vị quan tâm chỉ giáo!",GetName())
---off--	NewWorld(103, 1845, 2983)			--把玩家传送到门派入口

end;

function return_yes()
	NewWorld(103, 1845, 2983)			--把玩家传送到门派入口
end;

function sl_check_yes()			-- 按技能确定任务变量的检查。。。尚未相应更新
	if (GetSeries() ~= 2) then
		Talk(1,"","Ngũ hành của ngươi khác hệ Kim với bọn ta!  Đến đây làm gì? Hãy lên diễn đàn học hỏi đi!")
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
	Say("Sư đệ! Sư phụ lại phái đệ xuống núi ư?",2,"Vâng! Nhờ sư huynh đưa đệ về núi!/return_yes","Xin thay ta vấn an sư phụ /no")
end

function Uworld1000_jiaoyushaolin()
	nt_setTask(1000,260)
	Msg2Player("Đệ tử tiếp dẫn Thiếu Lâm bảo bạn đã là đệ tử của môn phái, có thể trực tiếp đi gặp Long Ngũ nói chuyện.")
end

function no()
end;
